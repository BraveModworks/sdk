# Bar auto-hide example

Hide the toolbar and bookmark bar until the pointer reaches the top edge.
The host keeps the bars visible after the site changes, and while a prompt,
warning or menu is open.

```sh
cargo run --locked -p bms-sdk -- test --host mock examples/bar-auto-hide --scenario examples/fixtures/bar-auto-hide.json
```

This is an offline example. It doesn't change a real browser.
