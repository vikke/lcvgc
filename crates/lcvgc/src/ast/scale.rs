use crate::ast::keyword::keyword_enum;
use crate::domain::pitch::NoteName;

keyword_enum! {
    /// スケールの種類
    /// Scale type
    pub enum ScaleType {
        /// メジャー（長調）
        /// Major
        Major => "major", reserved: false, "メジャー";
        /// ナチュラルマイナー（自然短音階）
        /// Natural minor
        Minor => "minor", reserved: false, "ナチュラルマイナー";
        /// ハーモニックマイナー（和声短音階）
        /// Harmonic minor
        HarmonicMinor => "harmonic_minor", reserved: false, "ハーモニックマイナー";
        /// メロディックマイナー（旋律短音階）
        /// Melodic minor
        MelodicMinor => "melodic_minor", reserved: false, "メロディックマイナー";
        /// ドリアン
        /// Dorian
        Dorian => "dorian", reserved: false, "ドリアン";
        /// フリジアン
        /// Phrygian
        Phrygian => "phrygian", reserved: false, "フリジアン";
        /// リディアン
        /// Lydian
        Lydian => "lydian", reserved: false, "リディアン";
        /// ミクソリディアン
        /// Mixolydian
        Mixolydian => "mixolydian", reserved: false, "ミクソリディアン";
        /// ロクリアン
        /// Locrian
        Locrian => "locrian", reserved: false, "ロクリアン";
    }
}

/// スケール定義
/// Scale definition
#[derive(Debug, Clone, PartialEq)]
pub struct ScaleDef {
    /// ルート音名
    /// Root note name
    pub root: NoteName,
    /// スケールの種類
    /// Scale type
    pub scale_type: ScaleType,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_has_9_scale_types() {
        assert_eq!(ScaleType::ALL.len(), 9);
    }

    #[test]
    fn keyword_matches_dsl_spelling() {
        let keywords: Vec<&str> = ScaleType::ALL.iter().map(|t| t.keyword()).collect();
        assert_eq!(
            keywords,
            vec![
                "major",
                "minor",
                "harmonic_minor",
                "melodic_minor",
                "dorian",
                "phrygian",
                "lydian",
                "mixolydian",
                "locrian"
            ]
        );
    }

    #[test]
    fn from_keyword_roundtrips_all() {
        for t in ScaleType::ALL {
            assert_eq!(ScaleType::from_keyword(t.keyword()), Some(t));
        }
    }

    #[test]
    fn from_keyword_rejects_unknown_and_partial() {
        assert_eq!(ScaleType::from_keyword("blues"), None);
        assert_eq!(ScaleType::from_keyword("harmonic"), None);
        assert_eq!(ScaleType::from_keyword("majorx"), None);
        assert_eq!(ScaleType::from_keyword(""), None);
    }
}
