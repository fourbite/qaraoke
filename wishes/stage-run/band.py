import re
p='crates/qaraoke/src/main_window/tests/trying.rs'; s=open(p).read()
i=s.index("fn a_mistake_is_drawn_below_the_lyrics")
t=s[i:]
t=t.replace("let room = english();","let room = english(); if std::env::var(\"BAND\").unwrap() == \"th\" { room.lock().unwrap().language = Language::Thai; }",1)
j=t.index("let band = party.cx.debug_bounds")
t=t[:j]+'''{ let (w, h) = (shown.image.size().width.0, shown.image.size().height.0);
 let mut out = format!("P6 {w} {h} 255\\n").into_bytes();
 out.extend(shown.image.pixels().iter().flat_map(|it| [it[2], it[1], it[0]]));
 fs::write(format!("/tmp/band-{}.ppm", std::env::var("BAND").unwrap()), out).unwrap(); }
 '''+t[j:]
open(p,'w').write(s[:i]+t)
