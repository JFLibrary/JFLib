//! Ein kleines Programm für den Debugger
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
struct Punkt {
    x: i32,
    y: i32,
}

impl Punkt {
    fn neu(x: i32, y: i32) -> Self {
        Punkt { x, y }
    }

    fn abstand(&self, o: &Punkt) -> i32 {
        (self.x - o.x).abs() + (self.y - o.y).abs()
    }
}

fn wege(punkte: &[Punkt]) -> BTreeMap<usize, i32> {
    let mut m = BTreeMap::new();
    for (i, w) in punkte.windows(2).enumerate() {
        let d = w[0].abstand(&w[1]);
        m.insert(i, d);
    }
    m
}

fn main() {
    let punkte = vec![Punkt::neu(0, 0), Punkt::neu(3, 4), Punkt::neu(-1, 2)];
    let m = wege(&punkte);
    let summe: i32 = m.values().sum();
    println!("Summe {summe}");
}
