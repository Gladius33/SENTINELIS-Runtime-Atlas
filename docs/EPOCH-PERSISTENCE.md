# Epoch persistence on QNX 8

A service must reserve its epoch before opening a channel. Each service holds a process lock for its lifetime. Under that lock, startup rejects malformed marker names and epochs at or below the largest marker for the role. The marker is created exclusively. Even an empty marker left after an error prevents reuse. Never remove a marker, restore older state, or retry a command with an uncertain outcome. Preserve the state and reconcile it with the operator before a new signed epoch.

## Storage conditions

Use separate persistent, service-owned directories with mode 0700 and trusted ancestors. Review the image and the actual mount. This implementation requires writable QNX6 Power-Safe storage on QNX. The default mandatory device synchronization, notification of snapshot failures and a storage chain that honors flushes are deployment prerequisites. Reject configurations that suppress errors, disable synchronization or discard flushes. The filesystem type check cannot establish what the hardware or hypervisor does with a flush.

On the tested QNX 8.0.0 x86-64 guest, a directory opened read-only accepted `fstat`, while `fsync` on that descriptor returned `EINVAL`. Both service accounts reproduced this on dedicated diagnostic directories. A successful file flush followed by the directory error left a complete marker and a closed service. The [QNX fsync reference](https://www.qnx.com/developers/docs/8.0/com.qnx.doc.neutrino.lib_ref/topic/f/fsync.html) documents this error for unsupported synchronized I/O.

The [Power-Safe architecture](https://www.qnx.com/developers/docs/8.0/com.qnx.doc.neutrino.sys_arch/topic/fsys_QNX6_performance.html) describes filesystem-wide snapshots for regular file synchronization. Check the [driver options and storage requirements](https://www.qnx.com/developers/docs/8.0/com.qnx.doc.neutrino.utilities/topic/f/fs-qnx6.so.html) on the deployment image.

## Algorithm and limits

1. On QNX, verify the path resolves to the same directory as the opened descriptor and that `statvfs` identifies a writable QNX6 volume. An unsupported volume blocks startup.
2. Check the high-water mark, create the marker exclusively, save its file identity and require a complete write, a successful `fsync` and a successful close.
3. Reopen by name relative to the same directory without following links. Check the device, inode, file kind, link count, ownership, permissions and exact contents. Require a second regular-file `fsync` and close. On QNX6 the synchronization request covers the filesystem. It does not provide a receipt for a second distinct on-disk snapshot if nothing changed. The host path also requires directory synchronization.
4. Any error blocks readiness. Diagnostics identify the operation and error number. For validation errors the code assigns an explicit error such as `EIO` for a short write. The QNX path is selected before writing. There is no fallback after a failed synchronization.

## What survives a restart

A regular file flush covers the file data and its own metadata. Portable code cannot infer that the parent directory entry has reached durable storage from that call alone. Reopening the name and comparing the bytes catches a missing, replaced or malformed marker visible to the running system. Cache visibility alone cannot demonstrate crash persistence. On QNX6 the argument for the directory entry relies on the documented filesystem-wide snapshot semantics and the device honoring synchronization. On other filesystems the portable host test path still requires the separate directory flush. QNX rejects volumes other than QNX6.

After each approved service shutdown the same signed epoch must be refused independently by both roles. This checks service restarts on a mounted volume. A cold read of an older marker checks a separate persistence boundary. Neither test establishes durability through every failure of the medium, hypervisor or power supply. The contents identify a claimed epoch by filename. They do not store balances, acknowledgements or the outcome of an in-flight operation. Preserve the last statuses and independently reconcile simulated effects before authorizing a new epoch.

## Test procedure

Run `python3 tests/test_epoch_store.py` on Linux for injected errors. The test checks ten storage failure paths and rejection of the associated epochs. To reproduce the original primitive measurements, compile the standalone diagnostic with your own QNX SDP 8 installation.

```sh
qcc -Vgcc_ntox86_64 -std=c11 -D_QNX_SOURCE -O2 -Wall -Wextra -Werror \
  qnx/runtime/persistence_probe.c -lsecpol -o /path/to/private-output/persistence-probe
```

Use only a fresh, empty diagnostic directory on the same filesystem under the selected non-root account. Never pass a runtime state directory. The diagnostic takes the directory path as its sole argument, uses a fixed diagnostic filename and leaves it for inspection. It deliberately tests directory synchronization and reports failure if any tested I/O primitive fails. Check the individual results. A successful reopen in the same boot checks name visibility and content. To verify persistence across a restart, separately compare the marker names and hashes after an approved restart. Neither check proves survival of arbitrary power loss, administrative deletion or disk rollback.
