#[derive(Clone, Debug)]
pub struct IdGen {
    next: u64,
}

impl Default for IdGen {
    fn default() -> Self {
        Self { next: 1 }
    }
}

impl IdGen {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mint(&mut self) -> String {
        let id = format!("n{}", self.next);
        self.next += 1;
        id
    }

    pub fn observe(&mut self, id: &str) {
        if let Some(rest) = id.strip_prefix('n') {
            if let Ok(n) = rest.parse::<u64>() {
                if n >= self.next {
                    self.next = n + 1;
                }
            }
        }
    }
}
