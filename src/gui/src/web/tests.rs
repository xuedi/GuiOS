use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use super::protocol::Picture;
use super::*;

/// Remembers all orders, and has the news that a test puts into it.
#[derive(Clone, Default)]
pub struct Example {
    pub orders: Rc<RefCell<Vec<Order>>>,
    pub news: Rc<RefCell<VecDeque<News>>>,
    pub crashed: Rc<RefCell<bool>>,
}

impl Web for Example {
    fn open(&self) -> Result<Box<dyn Page>, String> {
        *self.crashed.borrow_mut() = false;
        Ok(Box::new(self.clone()))
    }
}

impl Page for Example {
    fn number(&self) -> u32 {
        1
    }

    fn order(&mut self, order: Order) {
        self.orders.borrow_mut().push(order);
    }

    fn news(&mut self) -> Result<Option<News>, String> {
        if *self.crashed.borrow() {
            return Err("it crashed".into());
        }
        Ok(self.news.borrow_mut().pop_front())
    }
}

#[test]
fn addresses_and_searches() {
    let is = |text: &str, expected: &str| assert_eq!(address(text).as_deref(), Some(expected));
    is("servo.org", "https://servo.org");
    is(" servo.org/blog?a=b c ".trim_end_matches("b c "), "https://servo.org/blog?a=");
    is("http://servo.org", "http://servo.org");
    is("about:blank", "about:blank");
    is("localhost:8000/a", "http://localhost:8000/a");
    is("10.0.2.2", "http://10.0.2.2");
    is("servo", "https://html.duckduckgo.com/html/?q=servo");
    is("what is 1.5 & 2?", "https://html.duckduckgo.com/html/?q=what+is+1.5+%26+2%3F");
    is("42", "https://html.duckduckgo.com/html/?q=42");
    assert_eq!(address("  "), None);
}

#[test]
fn messages_survive_the_way() {
    let orders = [
        Order::Size(1200, 800, 1.5),
        Order::Load("https://servo.org/?a=b c".into()),
        Order::Back,
        Order::Forward,
        Order::Reload,
        Order::Move(-3, 4),
        Order::Press(1, 2),
        Order::Release(1, 2),
        Order::Leave,
        Order::Scroll(1, 2, -1.0),
        Order::Key(" ".into()),
        Order::Key("Enter".into()),
        Order::Visible(false),
        Order::Free(7),
    ];
    for order in orders {
        assert_eq!(Order::parse(&order.to_text()), Some(order));
    }
    let picture =
        Picture { number: 1, width: 2, height: 3, stride: 256, offset: 0, modifier: u64::MAX };
    let news = [
        News::Address("https://servo.org/".into()),
        News::Title("".into()),
        News::Loading(true),
        News::History(true, false),
        News::Link("https://servo.org/blog".into()),
        News::Picture(picture),
        News::Frame(1),
        News::Gone(1),
    ];
    for news in news {
        assert_eq!(News::parse(&news.to_text()), Some(news));
    }
    for wrong in ["", "size 1", "press 1 b", "picture 1 2 3", "nonsense 4"] {
        assert_eq!((Order::parse(wrong), News::parse(wrong)), (None, None));
    }
}
