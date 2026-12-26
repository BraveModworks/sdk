# Mouse gestures example

Hold the right mouse button and draw a line to go back, go forward or close a
tab. The example also declares rocker gestures and right-button scrolling.

```sh
cargo run --locked -p bms-sdk -- test --host mock examples/mouse-gestures --scenario examples/fixtures/mouse-gestures.json
```

This is an offline example. It doesn't change a real browser.
