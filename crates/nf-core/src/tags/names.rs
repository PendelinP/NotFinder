//! The names Finder gives its seven colour tags, per language.
//!
//! A tag is stored on the file under its name, so "red" is `Red` on an
//! English Mac and `Rot` on a German one. AppKit doesn't tell: it answers
//! in the app's language, which is English for NotFinder. Finder's own
//! list ([`ColorNames::detect`]) does, and this table says which of its
//! names is which colour. No name stands for two colours.

use std::sync::OnceLock;

use super::{same_name, Tag, COLORS};

/// Language, then the names of colours 1 to 7: gray, green, purple, blue,
/// yellow, red, orange. English comes first: it is the fallback.
/// Languages whose names are all the same as another's are left out.
#[rustfmt::skip]
const NAMES: &[(&str, [&str; COLORS])] = &[
    ("en", ["Gray", "Green", "Purple", "Blue", "Yellow", "Red", "Orange"]),
    ("en_GB", ["Grey", "Green", "Purple", "Blue", "Yellow", "Red", "Orange"]),
    ("de", ["Grau", "Grün", "Lila", "Blau", "Gelb", "Rot", "Orange"]),
    ("ar", ["رمادي", "أخضر", "أرجواني", "أزرق", "أصفر", "أحمر", "برتقالي"]),
    ("ca", ["Grisa", "Verda", "Morada", "Blava", "Groga", "Vermella", "Taronja"]),
    ("cs", ["Šedá", "Zelená", "Fialová", "Modrá", "Žlutá", "Červená", "Oranžová"]),
    ("da", ["Grå", "Grøn", "Lilla", "Blå", "Gul", "Rød", "Orange"]),
    ("el", ["Γκρι", "Πράσινο", "Μοβ", "Μπλε", "Κίτρινο", "Κόκκινο", "Πορτοκαλί"]),
    ("es", ["Gris", "Verde", "Morado", "Azul", "Amarillo", "Rojo", "Naranja"]),
    ("fi", ["Harmaa", "Vihreä", "Violetti", "Sininen", "Keltainen", "Punainen", "Oranssi"]),
    ("fr", ["Gris", "Vert", "Violet", "Bleu", "Jaune", "Rouge", "Orange"]),
    ("he", ["אפור", "ירוק", "סגול", "כחול", "צהוב", "אדום", "כתום"]),
    ("hi", ["धूसर", "हरा", "जामुनी", "नीला", "पीला", "लाल", "नारंगी"]),
    ("hr", ["Siva", "Zelena", "Ljubičasta", "Plava", "Žuta", "Crvena", "Narančasta"]),
    ("hu", ["Szürke", "Zöld", "Bíbor", "Kék", "Sárga", "Piros", "Narancs"]),
    ("id", ["Abu-Abu", "Hijau", "Ungu", "Biru", "Kuning", "Merah", "Oranye"]),
    ("it", ["Grigio", "Verde", "Viola", "Blu", "Giallo", "Rosso", "Arancione"]),
    ("ja", ["グレイ", "グリーン", "パープル", "ブルー", "イエロー", "レッド", "オレンジ"]),
    ("ko", ["회색", "초록색", "보라색", "파란색", "노란색", "빨간색", "주황색"]),
    ("ms", ["Kelabu", "Hijau", "Ungu", "Biru", "Kuning", "Merah", "Jingga"]),
    ("nl", ["Grijs", "Groen", "Paars", "Blauw", "Geel", "Rood", "Oranje"]),
    ("no", ["Grå", "Grønn", "Lilla", "Blå", "Gul", "Rød", "Oransje"]),
    ("pl", ["Szary", "Zielony", "Purpurowy", "Niebieski", "Żółty", "Czerwony", "Pomarańczowy"]),
    ("pt_BR", ["Cinza", "Verde", "Roxo", "Azul", "Amarelo", "Vermelho", "Laranja"]),
    ("pt_PT", ["Cinzento", "Verde", "Roxo", "Azul", "Amarelo", "Vermelho", "Laranja"]),
    ("ro", ["Gri", "Verde", "Mov", "Albastru", "Galben", "Roșu", "Portocaliu"]),
    ("ru", ["Серый", "Зеленый", "Лиловый", "Синий", "Желтый", "Красный", "Оранжевый"]),
    ("sk", ["Sivá", "Zelená", "Fialová", "Modrá", "Žltá", "Červená", "Oranžová"]),
    ("sl", ["Siva", "Zelena", "Vijolična", "Modra", "Rumena", "Rdeča", "Oranžna"]),
    ("sv", ["Grå", "Grön", "Lila", "Blå", "Gul", "Röd", "Orange"]),
    ("th", ["สีเทา", "สีเขียว", "สีม่วง", "สีน้ำเงิน", "สีเหลือง", "สีแดง", "สีส้ม"]),
    ("tr", ["Gri", "Yeşil", "Mor", "Mavi", "Sarı", "Kırmızı", "Turuncu"]),
    ("uk", ["Сірий", "Зелений", "Бузковий", "Синій", "Жовтий", "Червоний", "Оранжевий"]),
    ("vi", ["Xám", "Lục", "Tía", "Lam", "Vàng", "Đỏ", "Cam"]),
    ("zh_CN", ["灰色", "绿色", "紫色", "蓝色", "黄色", "红色", "橙色"]),
    ("zh_HK", ["灰色", "綠色", "紫色", "藍色", "黃色", "紅色", "橙色"]),
];

/// Asks Finder for the names; the app sets it ([`set_names_source`]).
static SOURCE: OnceLock<fn() -> ColorNames> = OnceLock::new();

/// Say how [`ColorNames::of_this_mac`] finds out. Call it once at launch,
/// before the first listing.
pub fn set_names_source(source: fn() -> ColorNames) {
    let _ = SOURCE.set(source);
}

/// What the seven colour tags are called on this Mac.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColorNames([String; COLORS]);

impl Default for ColorNames {
    fn default() -> Self {
        ColorNames(NAMES[0].1.map(String::from))
    }
}

impl ColorNames {
    /// This Mac's names, asked for once, when a listing first needs them.
    /// Blocks briefly then.
    pub fn of_this_mac() -> &'static ColorNames {
        static NAMES: OnceLock<ColorNames> = OnceLock::new();
        NAMES.get_or_init(|| SOURCE.get().map(|ask| ask()).unwrap_or_default())
    }

    /// The names Finder uses: the language most of `favorites` (Finder's
    /// tag list) are in, which stays the one it was set up in when the
    /// Mac's language changes. Without a hint there, the first of
    /// `languages` (the preferred ones, like `de-AT`) in the table.
    pub fn detect(favorites: &[String], languages: &[String]) -> ColorNames {
        let hits = |names: &[&str; COLORS]| {
            names
                .iter()
                .filter(|name| favorites.iter().any(|f| same_name(f, name)))
                .count()
        };
        let preferred = languages.iter().find_map(|l| row_for(l)).unwrap_or(0);
        let mut best = preferred;
        for (ix, (_, names)) in NAMES.iter().enumerate() {
            if hits(names) > hits(&NAMES[best].1) {
                best = ix;
            }
        }
        ColorNames(NAMES[best].1.map(String::from))
    }

    /// The name of colour 1 to 7.
    pub fn name(&self, color: u8) -> Option<&str> {
        let ix = usize::from(color).checked_sub(1)?;
        self.0.get(ix).map(String::as_str)
    }

    /// The colour tag of colour 1 to 7.
    pub fn tag(&self, color: u8) -> Option<Tag> {
        self.name(color).map(|name| Tag::new(name, color))
    }

    /// If `name` is a colour tag's, in English or on this Mac: all the
    /// names it has in these two. Names in other languages don't count,
    /// because they are also words and people ("Viola", "Cam").
    pub fn also_called(&self, name: &str) -> Vec<&str> {
        let english = NAMES.iter().filter(|(l, _)| l.starts_with("en"));
        let names_of = |ix: usize| {
            let own = self.0[ix].as_str();
            english
                .clone()
                .map(move |(_, names)| names[ix])
                .chain([own])
        };
        (0..COLORS)
            .find(|&ix| names_of(ix).any(|n| same_name(n, name)))
            .map(|ix| names_of(ix).collect())
            .unwrap_or_default()
    }
}

/// The colour a tag name stands for in any language, if it does.
pub fn color_of(name: &str) -> Option<u8> {
    NAMES.iter().find_map(|(_, names)| {
        let ix = names.iter().position(|n| same_name(n, name))?;
        Some(ix as u8 + 1)
    })
}

/// The table row for a language tag such as `de-AT` or `zh-Hant-TW`.
fn row_for(language: &str) -> Option<usize> {
    let language = language.replace('-', "_");
    let base = language.split('_').next().unwrap_or_default();
    let key = match base {
        "zh" if ["Hant", "TW", "HK", "MO"]
            .iter()
            .any(|s| language.contains(s)) =>
        {
            "zh_HK"
        }
        "zh" => "zh_CN",
        "pt" if language != "pt" && !language.contains("BR") => "pt_PT",
        "pt" => "pt_BR",
        "nb" | "nn" => "no",
        _ => base,
    };
    let find = |key: &str| NAMES.iter().position(|(l, _)| *l == key);
    find(&language).or_else(|| find(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn finders_list_decides_over_the_language() {
        // An English Mac whose Finder was set up in German.
        let favorites = strings(&["", "Rot", "Orange", "Gelb", "Grün", "Blau", "Lila", "Grau"]);
        let names = ColorNames::detect(&favorites, &strings(&["en-AT", "de-AT"]));
        assert_eq!(names.name(6), Some("Rot"));
        assert_eq!(names.name(1), Some("Grau"));
        assert_eq!(names.name(0), None);
        assert_eq!(names.name(8), None);
    }

    #[test]
    fn own_and_missing_favorites_still_tell_the_language() {
        let favorites = strings(&["Rechnung", "Gelb"]);
        let names = ColorNames::detect(&favorites, &strings(&["en-US"]));
        assert_eq!(names.name(4), Some("Blau"));
        // "Orange" is the same in five languages: the Mac's one counts.
        let names = ColorNames::detect(&strings(&["Orange"]), &strings(&["fr-FR"]));
        assert_eq!(names.name(6), Some("Rouge"));
        // British and American names differ only in gray.
        let names = ColorNames::detect(&strings(&["Grey", "Red"]), &strings(&["en-US"]));
        assert_eq!(names.name(1), Some("Grey"));
    }

    #[test]
    fn without_a_list_the_mac_language_counts() {
        let first = |languages: &[&str]| {
            ColorNames::detect(&[], &strings(languages))
                .name(6)
                .unwrap()
                .to_string()
        };
        assert_eq!(first(&["de-AT"]), "Rot");
        assert_eq!(first(&["en-GB"]), "Red");
        assert_eq!(first(&["nb-NO"]), "Rød");
        assert_eq!(first(&["pt-PT"]), "Vermelho");
        assert_eq!(first(&["zh-Hant-TW"]), "紅色");
        assert_eq!(first(&["zh-Hans-CN"]), "红色");
        assert_eq!(first(&["xx", "it-IT"]), "Rosso");
        assert_eq!(first(&[]), "Red");
    }

    #[test]
    fn no_name_stands_for_two_colours() {
        for (_, names) in NAMES {
            for (ix, name) in names.iter().enumerate() {
                assert_eq!(color_of(name), Some(ix as u8 + 1), "{name}");
            }
        }
        assert_eq!(color_of("rot"), Some(6));
        assert_eq!(color_of("Invoice"), None);
    }

    #[test]
    fn other_names_of_a_colour_tag() {
        let german = ColorNames::detect(&[], &strings(&["de"]));
        assert_eq!(german.also_called("red"), ["Red", "Red", "Rot"]);
        assert_eq!(german.also_called("ROT"), ["Red", "Red", "Rot"]);
        assert_eq!(german.also_called("grey"), ["Gray", "Grey", "Grau"]);
        assert!(german.also_called("Rouge").is_empty());
        assert!(german.also_called("Client A").is_empty());
    }
}
