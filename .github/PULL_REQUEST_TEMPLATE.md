## What does this change?

## How did you test it?

## Checklist
- [ ] `cargo check --release` passes
- [ ] Calls into codec/tag crates go through `platform::guard`
- [ ] New theme/EQ fields keep old `.gat` / `.gaeq` files loading
- [ ] README / CHANGELOG updated if user-visible
