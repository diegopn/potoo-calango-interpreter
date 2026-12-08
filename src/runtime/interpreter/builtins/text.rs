pub(super) fn single_case_mapping(character: char, uppercase: bool) -> Option<u16> {
    if uppercase {
        let mut mapping = character.to_uppercase();
        encode_single_case_mapping(&mut mapping)
    } else {
        let mut mapping = character.to_lowercase();
        encode_single_case_mapping(&mut mapping)
    }
}

fn encode_single_case_mapping(mapping: &mut impl Iterator<Item = char>) -> Option<u16> {
    let character = mapping.next()?;
    if mapping.next().is_some() {
        return None;
    }
    let mut utf16 = [0; 2];
    Some(character.encode_utf16(&mut utf16)[0])
}

#[cfg(test)]
mod case_mapping_tests {
    use super::single_case_mapping;

    #[test]
    fn single_character_case_changes_without_expanding() {
        assert_eq!(single_case_mapping('a', true), Some('A' as u16));
        assert_eq!(single_case_mapping('A', false), Some('a' as u16));
    }

    #[test]
    fn multi_character_case_changes_keep_the_original_character() {
        assert_eq!(single_case_mapping('ß', true), None);
        assert_eq!(single_case_mapping('İ', false), None);
    }
}
