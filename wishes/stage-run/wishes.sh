mkdir -p out
cargo build --locked -p qaraoke --example scripts && cargo build --locked -p qaraoke
for r in none; do for n in; do (d=wishes/$r/$n/stage; target/debug/qaraoke --check $d > out/$r-$n.txt; echo "exit $?" >> out/$r-$n.txt
target/debug/examples/scripts folder $d out/$r-$n.png 1920 1080 21 2>> out/$r-$n.txt) & done; done; wait
target/debug/examples/scripts folder plugins/start-here out/start-here.png 1920 1080 21
time target/debug/qaraoke --check plugins/start-here
