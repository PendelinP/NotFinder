//! The "Signed" / "Signature" row from `codesign -dv --verbose=2` output
//! (docs/specs/29-get-info.md, 32 §6). Pure.

use nf_i18n::tr;

/// A code signature, as shown in the Information rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Signature {
    /// Signed; the first signing authority, e.g. "Developer ID Application: …".
    Authority(String),
    /// Signed without a named authority (ad-hoc).
    Signed,
    /// An app bundle without a valid signature.
    NotSigned,
}

impl Signature {
    pub fn label(&self) -> String {
        match self {
            Signature::Authority(name) => name.clone(),
            Signature::Signed => tr("Signed").to_string(),
            Signature::NotSigned => tr("Not signed").to_string(),
        }
    }

    /// Interpret `codesign -dv` output (it writes to stderr). `success` is
    /// the exit status. Unsigned items get a row only if they are apps.
    pub fn from_codesign(output: &str, success: bool, is_app: bool) -> Option<Signature> {
        let unsigned = || is_app.then_some(Signature::NotSigned);
        if !success || output.contains("not signed at all") {
            return unsigned();
        }
        let authority = output
            .lines()
            .find_map(|line| line.trim().strip_prefix("Authority="))
            .map(|a| a.trim().to_string())
            .filter(|a| !a.is_empty());
        match authority {
            Some(name) => Some(Signature::Authority(name)),
            None if output.contains("Signature=") || output.contains("CodeDirectory") => {
                Some(Signature::Signed)
            }
            None => unsigned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_authority() {
        let out = "Executable=/A.app/Contents/MacOS/A\nSignature size=4202\n\
                   Authority=Developer ID Application: Someone (ABC)\n\
                   Authority=Developer ID Certification Authority\n";
        assert_eq!(
            Signature::from_codesign(out, true, true),
            Some(Signature::Authority(
                "Developer ID Application: Someone (ABC)".into()
            ))
        );
    }

    #[test]
    fn adhoc_is_signed() {
        let out = "Executable=/x\nCodeDirectory v=20400 size=1 flags=0x2(adhoc)\nSignature=adhoc\n";
        assert_eq!(
            Signature::from_codesign(out, true, false),
            Some(Signature::Signed)
        );
    }

    #[test]
    fn unsigned() {
        let out = "/tmp/a.txt: code object is not signed at all\n";
        assert_eq!(Signature::from_codesign(out, false, false), None);
        assert_eq!(
            Signature::from_codesign(out, false, true),
            Some(Signature::NotSigned)
        );
        assert_eq!(Signature::NotSigned.label(), "Not signed");
    }
}
