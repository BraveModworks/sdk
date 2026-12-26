# Split tiles example

Tile three or four tabs in a grid. Two tabs keep the browser's own split view,
and so does a window that is too small.

```sh
cargo run --locked -p bms-sdk -- test --host mock examples/split-tiles --scenario examples/fixtures/split-tiles.json
```

This is an offline example. It doesn't change a real browser.
