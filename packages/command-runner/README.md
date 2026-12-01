# Command runner

Executes typed commands on a bounded serial worker, returns terminal messages by owner, and supplies clock-free pacing policies. The composition root owns the runner and chooses how to interpret each descriptor.

Run `cargo test -p yaai-command-runner` for the runner, pacing and TEA allocation cases.
