use std::{collections::BTreeMap, fs, path::PathBuf};

/// Best score per game, stored as `name=score` lines.
pub struct HighScores {
    path: PathBuf,
    best: BTreeMap<String, u32>,
}

impl HighScores {
    /// Loads scores from `path`. A missing file or bad lines count as no score.
    pub fn load(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let best = fs::read_to_string(&path)
            .unwrap_or_default()
            .lines()
            .filter_map(|line| {
                let (name, score) = line.split_once('=')?;
                Some((name.trim().to_string(), score.trim().parse().ok()?))
            })
            .collect();
        Self { path, best }
    }

    pub fn get(&self, name: &str) -> u32 {
        self.best.get(name).copied().unwrap_or(0)
    }

    /// Saves `score` if it beats the current best. Returns whether it did.
    pub fn record(&mut self, name: &str, score: u32) -> bool {
        if score <= self.get(name) {
            return false;
        }
        self.best.insert(name.to_string(), score);
        let contents: String = self.best.iter().map(|(n, s)| format!("{n}={s}\n")).collect();
        if let Err(e) = fs::write(&self.path, contents) {
            eprintln!("could not save {}: {e}", self.path.display());
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_best_score_across_loads() {
        let path = std::env::temp_dir().join(format!("rust-games-{}.txt", std::process::id()));
        let mut scores = HighScores::load(&path);
        assert!(scores.record("Snake", 50));
        assert!(!scores.record("Snake", 40));
        assert_eq!(HighScores::load(&path).get("Snake"), 50);
        assert_eq!(HighScores::load(&path).get("Blocks"), 0);
        fs::remove_file(path).unwrap();
    }
}
