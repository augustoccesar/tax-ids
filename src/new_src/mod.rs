mod verify {
    use std::collections::HashMap;

    use crate::new_src::{tax_id, tax_id_type};

    trait VerifierClient {
        fn verify(&self, tax_id: &tax_id::TaxId);
    }

    struct Verifier {
        clients: HashMap<tax_id_type::TaxIdType, Box<dyn VerifierClient>>,
    }

    impl Verifier {
        fn register_vies(&mut self) {
            self.clients
                .insert(tax_id_type::TaxIdType::EuVat, Box::new(vies::Vies {}));
        }

        fn verify(&self, tax_id: &tax_id::TaxId) {
            match self.clients.get(&tax_id.r#type) {
                Some(client) => client.verify(tax_id),
                None => todo!(),
            }
        }
    }

    mod vies {
        pub struct Vies;

        impl super::VerifierClient for Vies {
            fn verify(&self, tax_id: &super::tax_id::TaxId) {
                todo!()
            }
        }
    }
}

mod country {
    #[derive(Clone, Debug, PartialEq)]
    pub enum TaxCountry {
        SE, // Sweden
        BR, // Brazil
        XI, // Northern Ireland
    }

    impl TaxCountry {
        pub fn alpha2_iso_code(&self) -> &'static str {
            match self {
                TaxCountry::SE => "SE",
                TaxCountry::BR => "BR",
                TaxCountry::XI => "GB",
            }
        }

        pub fn tax_alpha2_code(&self) -> &'static str {
            match self {
                TaxCountry::SE => "SE",
                TaxCountry::BR => "BR",
                TaxCountry::XI => "XI",
            }
        }

        pub fn all() -> &'static [TaxCountry] {
            &[TaxCountry::SE, TaxCountry::BR, TaxCountry::XI]
        }
    }
}

mod tax_id_type {
    use super::country::TaxCountry;
    use super::errors::TaxIdError;
    use regex::Regex;

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub enum TaxIdType {
        EuVat,
        Cpf,
        Cnpj,
    }

    impl TaxIdType {
        pub fn valid_types_for_country(country: &TaxCountry) -> &'static [TaxIdType] {
            match country {
                TaxCountry::SE => &[TaxIdType::EuVat],
                TaxCountry::BR => &[TaxIdType::Cpf, TaxIdType::Cnpj],
                TaxCountry::XI => &[TaxIdType::EuVat],
            }
        }

        pub fn valid_for_countries(&self) -> &'static [TaxCountry] {
            match self {
                TaxIdType::EuVat => &[TaxCountry::SE, TaxCountry::XI],
                TaxIdType::Cpf | TaxIdType::Cnpj => &[TaxCountry::BR],
            }
        }

        pub fn pattern_for_country(&self, country: &TaxCountry) -> Result<Regex, TaxIdError> {
            match (self, country) {
                (TaxIdType::EuVat, TaxCountry::SE) => Ok(Regex::new(r"^[0-9]{10}01$").unwrap()),
                (TaxIdType::EuVat, TaxCountry::XI) => {
                    Ok(Regex::new(r"^[0-9]{9}$|^[0-9]{12}$|^(HA|GD)[0-9]{3}$").unwrap())
                }
                (TaxIdType::Cpf, TaxCountry::BR) => {
                    Ok(Regex::new(r"^\d{3}\.\d{3}\.\d{3}\-\d{2}$").unwrap())
                }
                (TaxIdType::Cnpj, TaxCountry::BR) => {
                    Ok(Regex::new(r"^\d{2}\.\d{3}\.\d{3}\/\d{4}\-\d{2}$").unwrap())
                }
                _ => Err(TaxIdError::InvalidCombination),
            }
        }
    }
}

mod tax_id {
    use super::country::TaxCountry;
    use super::errors::TaxIdError;
    use super::tax_id_type::TaxIdType;
    use super::utils::remove_iso_alpha2_prefix;

    #[derive(Debug)]
    pub struct TaxId {
        pub country: TaxCountry,
        pub r#type: TaxIdType,
        pub number: String,
    }

    impl TaxId {
        pub fn validate(
            country: TaxCountry,
            tax_id_type: TaxIdType,
            value: &str,
        ) -> Result<Self, TaxIdError> {
            if !tax_id_type.valid_for_countries().contains(&country) {
                return Err(TaxIdError::InvalidCombination);
            }

            let pattern = tax_id_type.pattern_for_country(&country)?;
            let value_without_prefix = remove_iso_alpha2_prefix(&country, value);

            if !pattern.is_match(value_without_prefix) {
                return Err(TaxIdError::InvalidFormat(tax_id_type));
            }

            Ok(TaxId {
                country,
                r#type: tax_id_type,
                number: value_without_prefix.to_string(),
            })
        }
    }
}

mod errors {
    use thiserror::Error;

    #[derive(Debug, Error)]
    pub enum TaxIdError {
        #[error("Invalid format for {0:?} tax ID")]
        InvalidFormat(super::tax_id_type::TaxIdType),
        #[error("Invalid combination of country and tax ID type")]
        InvalidCombination,
        #[error("No valid tax ID found for the given value")]
        NoMatch,
    }
}

mod utils {
    use super::country::TaxCountry;

    pub fn remove_iso_alpha2_prefix<'a>(country: &TaxCountry, value: &'a str) -> &'a str {
        if value.starts_with(country.tax_alpha2_code()) {
            &value[country.tax_alpha2_code().len()..]
        } else {
            value
        }
    }
}

#[cfg(test)]
mod tests {
    use super::country::TaxCountry;
    use super::tax_id::TaxId;
    use super::tax_id_type::TaxIdType;

    #[test]
    fn test_validate_best_guess_with_country_code() {
        let t1 = TaxId::validate(TaxCountry::SE, TaxIdType::EuVat, "SE123456789001").unwrap();
        assert_eq!(t1.country, TaxCountry::SE);
        assert_eq!(t1.r#type, TaxIdType::EuVat);
        assert_eq!(t1.number, "123456789001"); // ISO-2 code removed
    }

    #[test]
    fn test_validate_best_guess_without_country_code() {
        let t1 = TaxId::validate(TaxCountry::BR, TaxIdType::Cpf, "123.456.789-00").unwrap();
        assert_eq!(t1.country, TaxCountry::BR);
        assert_eq!(t1.r#type, TaxIdType::Cpf);
        assert_eq!(t1.number, "123.456.789-00");
    }

    #[test]
    fn test_validate_with_country_valid() {
        let t1 = TaxId::validate(TaxCountry::BR, TaxIdType::Cpf, "123.456.789-00").unwrap();
        assert_eq!(t1.country, TaxCountry::BR);
        assert_eq!(t1.r#type, TaxIdType::Cpf);
        assert_eq!(t1.number, "123.456.789-00");
    }

    #[test]
    fn test_validate_with_country_invalid() {
        let result = TaxId::validate(TaxCountry::BR, TaxIdType::Cpf, "INVALID");
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_best_guess_invalid() {
        let result = TaxId::validate(TaxCountry::BR, TaxIdType::Cpf, "INVALID");
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_with_country_northern_ireland() {
        let t1 = TaxId::validate(TaxCountry::XI, TaxIdType::EuVat, "123456789").unwrap();
        assert_eq!(t1.country, TaxCountry::XI);
        assert_eq!(t1.r#type, TaxIdType::EuVat);
        assert_eq!(t1.number, "123456789");
    }

    #[test]
    fn test_validate_best_guess_northern_ireland() {
        let t1 = TaxId::validate(TaxCountry::XI, TaxIdType::EuVat, "XI123456789").unwrap();
        assert_eq!(t1.country, TaxCountry::XI);
        assert_eq!(t1.r#type, TaxIdType::EuVat);
        assert_eq!(t1.number, "123456789");
    }

    #[test]
    fn test_pattern_for_country_valid() {
        let pattern = TaxIdType::EuVat
            .pattern_for_country(&TaxCountry::SE)
            .unwrap();
        assert!(pattern.is_match("123456789001"));
    }

    #[test]
    fn test_pattern_for_country_invalid() {
        let result = TaxIdType::EuVat.pattern_for_country(&TaxCountry::BR);
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_with_type_valid() {
        let t1 = TaxId::validate(TaxCountry::SE, TaxIdType::EuVat, "SE123456789001").unwrap();
        assert_eq!(t1.country, TaxCountry::SE);
        assert_eq!(t1.r#type, TaxIdType::EuVat);
        assert_eq!(t1.number, "123456789001");
    }

    #[test]
    fn test_validate_with_type_northern_ireland() {
        let t1 = TaxId::validate(TaxCountry::XI, TaxIdType::EuVat, "XI123456789").unwrap();
        assert_eq!(t1.country, TaxCountry::XI);
        assert_eq!(t1.r#type, TaxIdType::EuVat);
        assert_eq!(t1.number, "123456789");
    }

    #[test]
    fn test_validate_with_type_brazil() {
        let t1 = TaxId::validate(TaxCountry::BR, TaxIdType::Cpf, "123.456.789-00").unwrap();
        assert_eq!(t1.country, TaxCountry::BR);
        assert_eq!(t1.r#type, TaxIdType::Cpf);
        assert_eq!(t1.number, "123.456.789-00");
    }

    #[test]
    fn test_validate_with_type_invalid() {
        let result = TaxId::validate(TaxCountry::SE, TaxIdType::EuVat, "INVALID");
        assert!(result.is_err());
    }
}
