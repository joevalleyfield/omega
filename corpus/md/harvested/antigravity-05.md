### Export / Packing (Source / Egress Side)
```bash
ptbundle pack origin/main..feature-branch \
    --output ./transfers/feature-xyz-bundle/ \
    --whitelist-ext png,jpg,svg
```
1. Identifies the delta object set via `git rev-list --objects`.
2. Emits `manifest.txt` with base prerequisites and tip references.
3. Compresses iterative text blobs and trees into `.delta.txt` when diffs are smaller than full text:
   - **`--thin` (default)**: Delta-compresses against basis objects in the repository reachable from prerequisite commits (`base..head`), omitting the basis objects from the bundle to minimize transfer size.
   - **`--no-thin`**: Disables external basis deltas, ensuring all objects lacking an internal basis within the bundle are stored in full (`.txt`) for complete standalone self-containment.
   - **`--no-delta`**: Disables delta compression entirely.
4. Partitions commits, trees, and blobs into `commits/`, `trees/`, and `blobs/`.
5. Routes non-whitelisted binaries to `quarantine/`.

### Import / Unpacking (Target / Ingress Side)
```bash
ptbundle unpack ./transfers/feature-xyz-bundle/ \
    [--sidechannel ./cdrom/quarantine/]
```
1. **Prerequisite Check**: Validates that the target repository contains all required base commits.
2. **Cryptographic Verification**: Reconstitutes Git objects from plain-text files and verifies that SHA calculations match the file names.
3. **Delta Patching**: Reconstitutes `.delta.txt` trees and blobs deterministically. Base objects are resolved from the bundle or looked up directly in the target repository's object database for thin bundles. Verifies bit-exact OIDs before injection.
4. **Object Injection**: Writes verified loose objects directly into the target `.git/objects` store.
5. **Ref Update**: Atomically updates or creates the specified branch reference.
