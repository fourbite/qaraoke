//! Whether another app on macOS is from the people who made this one.

use std::{path::Path, process::Command};

/// What an app has to be to count as another version of `app`: for one with a certificate, the same name from the same
/// team. `None` when it has no signature that can be read.
pub fn requirement_of(app: &Path) -> Option<String> {
    let said = codesign().args(["-d", "-r-"]).arg(app).output().ok()?;
    let said = String::from_utf8(said.stdout).ok()?;
    let (_, requirement) = said.split_once("designated => ")?;
    let requirement = requirement.lines().next()?;
    // Without a certificate, an app only counts as itself. Then the name is all there is to compare.
    Some(if requirement.starts_with("cdhash ") {
        "identifier \"dev.fourbite.qaraoke\"".to_owned()
    } else {
        requirement.to_owned()
    })
}

/// Whether the app is whole, as it was when it was signed, and is what `requirement` says.
pub fn is_signed(app: &Path, requirement: &str) -> bool {
    let verify = codesign()
        .args(["--verify", "--strict", "--deep", "-R"])
        .arg(format!("={requirement}"))
        .arg(app)
        .output();
    verify.is_ok_and(|verify| verify.status.success())
}

/// It comes with macOS.
fn codesign() -> Command {
    Command::new("/usr/bin/codesign")
}

#[cfg(test)]
pub mod tests {
    use std::fs;

    use super::*;

    const OURS: &str = "dev.fourbite.qaraoke";

    /// An app without a certificate that has this name.
    pub fn make_app(app: &Path, name: &str, version: &str) {
        let contents = app.join("Contents");
        fs::create_dir_all(contents.join("MacOS")).unwrap();
        fs::create_dir_all(contents.join("Resources")).unwrap();
        fs::copy("/usr/bin/true", contents.join("MacOS/qaraoke")).unwrap();
        fs::write(contents.join("Resources/sounds"), "sounds").unwrap();
        let about = format!("<version>{version}</version><channel>test</channel>");
        fs::write(contents.join("Resources/sq.version"), about).unwrap();
        // Velopack makes such a link too.
        let link = contents.join("MacOS/sq.version");
        std::os::unix::fs::symlink("../Resources/sq.version", link).unwrap();
        let info = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict>
            <key>CFBundleIdentifier</key><string>{name}</string>
            <key>CFBundleExecutable</key><string>qaraoke</string>
            <key>CFBundlePackageType</key><string>APPL</string></dict></plist>"#
        );
        fs::write(contents.join("Info.plist"), info).unwrap();
        let sign = codesign()
            .args(["--force", "--sign", "-"])
            .arg(app)
            .output();
        assert!(sign.unwrap().status.success());
    }

    #[test]
    fn an_app_that_was_changed_or_is_from_somebody_else_is_refused() {
        let folder = std::env::temp_dir().join(format!("qaraoke-signed-{}", std::process::id()));
        let app = |name: &str| folder.join(name).with_extension("app");
        let [ours, newer, other] = ["ours", "newer", "other"].map(app);
        make_app(&ours, OURS, "0.0.1");
        make_app(&newer, OURS, "0.0.2");
        make_app(&other, "com.example.other", "0.0.2");

        let requirement = requirement_of(&ours).unwrap();
        assert!(is_signed(&newer, &requirement));
        assert!(!is_signed(&other, &requirement));
        // What an app with a certificate asks for. An app without one never is that.
        let team = format!("identifier \"{OURS}\" and anchor apple generic");
        assert!(!is_signed(&newer, &team));

        fs::write(newer.join("Contents/Resources/sounds"), "others").unwrap();
        assert!(!is_signed(&newer, &requirement));
        let nothing = app("nothing");
        assert!(requirement_of(&nothing).is_none() && !is_signed(&nothing, &requirement));
        fs::remove_dir_all(&folder).unwrap();
    }

    /// The apps of macOS have a certificate, so this is how the requirement of a signed app is read.
    #[test]
    fn an_app_with_a_certificate_asks_for_the_same_certificate() {
        let system_app = Path::new("/System/Applications/Calculator.app");
        let requirement = requirement_of(system_app).unwrap();
        assert!(requirement.contains("anchor apple"), "{requirement}");
        assert!(is_signed(system_app, &requirement));
    }
}
