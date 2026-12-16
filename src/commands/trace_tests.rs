use super::*;

mod parse_package_tests {
    use super::*;

    #[test]
    fn parses_simple_package() {
        let expected = Ok(PackageSpec {
            name: "pkg-a",
            version: "1.0.0",
        });

        let result = parse_package("pkg-a@1.0.0");

        assert_eq!(result, expected);
    }

    #[test]
    fn parses_scoped_package() {
        let expected = Ok(PackageSpec {
            name: "@scope/pkg-a",
            version: "1.0.0",
        });

        let result = parse_package("@scope/pkg-a@1.0.0");

        assert_eq!(result, expected);
    }

    #[test]
    fn rejects_missing_version() {
        let expected = Err(ParseError::MissingVersion);

        let result = parse_package("pkg-a");
        assert_eq!(result, expected);

        let expected_invalid = Err(ParseError::InvalidVersion("".to_string()));

        let result = parse_package("pkg-a@");
        assert_eq!(result, expected_invalid);
    }

    #[test]
    fn rejects_non_version_tag() {
        let expected = Err(ParseError::InvalidVersion("latest".to_string()));

        let result = parse_package("pkg-a@latest");

        assert_eq!(result, expected);
    }

    #[test]
    fn rejects_empty_input() {
        let expected = Err(ParseError::Empty);

        let result = parse_package("");
        assert_eq!(result, expected);
    }

    #[test]
    fn supports_v_prefix() {
        let result = parse_package("pkg@v1.2.3");
        assert!(result.is_ok());
        assert_eq!(result.unwrap().version, "1.2.3");
    }

    #[test]
    fn trims_surrounding_whitespace() {
        let expected = Ok(PackageSpec {
            name: "pkg-a",
            version: "1.0.0",
        });

        let result = parse_package("  pkg-a@1.0.0  ");

        assert_eq!(result, expected);
    }
}
