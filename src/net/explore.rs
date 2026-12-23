use super::*;
use crate::ExploreTransport;
impl ExploreTransport for NetTransport {
    fn elapsed(&self) -> Duration {
        self.origin.elapsed()
    }
    fn begin_page(&mut self, deadline: Duration) {
        let now = Instant::now();
        let left = deadline.saturating_sub(now.duration_since(self.origin));
        self.budget = Budget(now, left.min(self.per_page));
        self.remaining = 64;
    }
    fn wait_until(&mut self, target: Duration) -> Result<(), NetError> {
        let delay = target.saturating_sub(self.elapsed());
        if delay >= self.budget.left()? {
            return Err(NetError::BudgetExpired);
        }
        std::thread::sleep(delay);
        self.budget.left().map(|_| ())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn earlier_deadline() {
        let mut t = NetTransport::new(Duration::from_secs(8));
        t.remaining = 0;
        t.begin_page(Duration::from_secs(3));
        assert!(t.budget.1 <= Duration::from_secs(3));
        assert_eq!(t.remaining, 64);
        t.begin_page(Duration::from_secs(60));
        assert_eq!(t.budget.1, Duration::from_secs(8));
    }
    #[test]
    fn impossible_wait() {
        let mut t = NetTransport::new(Duration::from_secs(5));
        t.begin_page(Duration::from_secs(2));
        assert_eq!(
            t.wait_until(Duration::from_secs(3)),
            Err(NetError::BudgetExpired)
        );
    }
}
