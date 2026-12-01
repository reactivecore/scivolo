/// The command-line options of every compiler that switch quirks (ADR 0152).
#[derive(clap::Args, Clone, Debug, Default)]
pub struct QuirkSwitches {
    /// Switches on compatibility quirk NAME (README, Quirks); repeatable.
    #[arg(long = "quirk", value_name = "NAME")]
    pub on: Vec<String>,
    /// Switches off compatibility quirk NAME; repeatable.
    #[arg(long = "no-quirk", value_name = "NAME")]
    pub off: Vec<String>,
}

impl QuirkSwitches {
    /// Determines the quirks the switches leave on; refuses an unknown or contradicting name.
    pub fn quirks(&self) -> Result<vm::Quirks, String> {
        vm::Quirks::switched(&self.on, &self.off)
    }
}

#[cfg(test)]
mod tests {
    use super::QuirkSwitches;
    use clap::Parser;

    #[derive(Parser)]
    struct Cli {
        #[command(flatten)]
        quirks: QuirkSwitches,
    }

    #[test]
    fn parses_quirk_options() {
        let quirks = |args: &[&str]| Cli::try_parse_from([&["c"], args].concat()).unwrap().quirks.quirks();
        let izumi = vm::Quirk::IzumiReflect;
        assert!(quirks(&[]).unwrap().has(izumi));
        assert!(!quirks(&["--no-quirk", "izumi-reflect"]).unwrap().has(izumi));
        assert!(quirks(&["--quirk", "izumi-reflect"]).unwrap().has(izumi));
        assert!(quirks(&["--quirk", "nope"]).is_err());
    }
}
