# chooser presets example

The grouped setting selects one complete, validated host policy. The author owns
the option names and policy values. This example runs in the synthetic host
only. Fixed native consumers refuse version 2 presets.

```sh
cargo run --locked -p bms-sdk -- test --host mock examples/chooser-presets --scenario examples/fixtures/chooser-presets.json
```
