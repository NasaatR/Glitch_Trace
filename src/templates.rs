//! Bounded text templates; no evaluation, scripts, host calls or IO.
use crate::core::Box2;
pub const DEFAULT: &str = "#{index}  {width} x {height}";
pub const HELP: &str = "{index} {x} {y} {cx} {cy} {width} {height} {area} {speed} {vx} {vy} {frame} {time}. Use {{ and }} for literal braces.";
const LIMIT: usize = 4096;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variable {
    Index,
    X,
    Y,
    Cx,
    Cy,
    Width,
    Height,
    Area,
    Speed,
    Vx,
    Vy,
    Frame,
    Time,
}
#[derive(Clone, Debug)]
enum Part {
    Text(String),
    Value(Variable, Option<usize>),
}
#[derive(Clone, Debug)]
pub struct Template {
    parts: Vec<Part>,
    pub needs_motion: bool,
    pub needs_time: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct Context {
    pub bounds: Box2,
    pub index: usize,
    pub scale: [f32; 2],
    pub origin: [f32; 2],
    pub canvas: [usize; 2],
    pub velocity: Option<[f32; 2]>,
    pub frame: f64,
    pub time: f64,
    pub decimals: usize,
}
impl Context {
    pub fn value(&self, v: Variable) -> Option<f64> {
        let b = self.bounds;
        let x = f64::from((b.x0 + self.origin[0]) / self.scale[0]);
        let y = f64::from((b.y0 + self.origin[1]) / self.scale[1]);
        let w = f64::from((b.x1 - b.x0) / self.scale[0]);
        let h = f64::from((b.y1 - b.y0) / self.scale[1]);
        Some(match v {
            Variable::Index => (self.index + 1) as f64,
            Variable::X => x,
            Variable::Y => y,
            Variable::Cx => x + w * 0.5,
            Variable::Cy => y + h * 0.5,
            Variable::Width => w,
            Variable::Height => h,
            Variable::Area => {
                100. * f64::from((b.x1 - b.x0) * (b.y1 - b.y0))
                    / (self.canvas[0].max(1) as f64 * self.canvas[1].max(1) as f64)
            }
            Variable::Speed => {
                let v = self.velocity?;
                f64::from(v[0].hypot(v[1]))
            }
            Variable::Vx => f64::from(self.velocity?[0]),
            Variable::Vy => f64::from(self.velocity?[1]),
            Variable::Frame => self.frame,
            Variable::Time => self.time,
        })
    }
}
pub fn number(value: f64, decimals: usize) -> String {
    let text = format!("{:.*}", decimals.min(3), value);
    if text.starts_with('-') && text[1..].chars().all(|c| c == '0' || c == '.') {
        text[1..].into()
    } else {
        text
    }
}
impl Template {
    pub fn parse(source: &str) -> Result<Self, String> {
        if source.contains('\0') || source.encode_utf16().count() > LIMIT {
            return Err("Template exceeds 4096 characters or contains a null".into());
        }
        let mut chars = source.chars().peekable();
        let mut parts = Vec::new();
        let mut text = String::new();
        let mut motion = false;
        let mut time = false;
        while let Some(c) = chars.next() {
            match c {
                '{' if chars.peek() == Some(&'{') => {
                    chars.next();
                    text.push('{');
                }
                '}' if chars.peek() == Some(&'}') => {
                    chars.next();
                    text.push('}');
                }
                '}' => return Err("Unmatched }. Use }} for a literal brace.".into()),
                '{' => {
                    if !text.is_empty() {
                        parts.push(Part::Text(std::mem::take(&mut text)));
                    }
                    let mut token = String::new();
                    let mut closed = false;
                    for c in chars.by_ref() {
                        if c == '}' {
                            closed = true;
                            break;
                        }
                        if c == '{' || token.len() > 40 {
                            return Err("Invalid template variable".into());
                        }
                        token.push(c);
                    }
                    if !closed {
                        return Err("Unclosed template variable".into());
                    }
                    let (name, precision) = match token.split_once(':') {
                        Some((name, d)) => {
                            let d = d.parse::<usize>().map_err(|_| "Precision must be 0–3")?;
                            if d > 3 {
                                return Err("Precision must be 0–3".into());
                            }
                            (name, Some(d))
                        }
                        None => (token.as_str(), None),
                    };
                    let var = match name {
                        "index" => Variable::Index,
                        "x" => Variable::X,
                        "y" => Variable::Y,
                        "cx" => Variable::Cx,
                        "cy" => Variable::Cy,
                        "width" => Variable::Width,
                        "height" => Variable::Height,
                        "area" => Variable::Area,
                        "speed" => Variable::Speed,
                        "vx" => Variable::Vx,
                        "vy" => Variable::Vy,
                        "frame" => Variable::Frame,
                        "time" => Variable::Time,
                        _ => return Err(format!("Unknown variable {{{name}}}. {HELP}")),
                    };
                    motion |= matches!(var, Variable::Speed | Variable::Vx | Variable::Vy);
                    time |= matches!(var, Variable::Frame | Variable::Time);
                    parts.push(Part::Value(var, precision));
                }
                _ => text.push(c),
            }
        }
        if !text.is_empty() {
            parts.push(Part::Text(text));
        }
        Ok(Self {
            parts,
            needs_motion: motion,
            needs_time: time,
        })
    }
    pub fn format(&self, context: &Context) -> Result<String, String> {
        let mut result = String::new();
        let mut units = 0;
        for part in &self.parts {
            let value = match part {
                Part::Text(t) => t.clone(),
                Part::Value(v, precision) => {
                    if let Some(value) = context.value(*v).filter(|v| v.is_finite()) {
                        let digits = precision.unwrap_or(
                            if matches!(v, Variable::Index | Variable::Frame) {
                                0
                            } else if *v == Variable::Time {
                                2
                            } else {
                                context.decimals
                            },
                        );
                        number(value, digits)
                    } else {
                        "--".into()
                    }
                }
            };
            units += value.encode_utf16().count();
            if units > LIMIT {
                return Err("Expanded template exceeds 4096 characters; shorten it".into());
            }
            result.push_str(&value);
        }
        Ok(result)
    }
}
pub fn default_source() -> String {
    DEFAULT.into()
}
pub fn is_default_source(s: &str) -> bool {
    s == DEFAULT
}
