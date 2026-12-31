# Repartition: room for Denial beside Android

`repartition` ends Android's `userdata` early and adds a `denial` partition
behind it, from the rescue over SSH. It needs Python on the computer and
nothing on the phone. It works only on this phone's table: `userdata` is the
last partition of `sda`, so no other one moves.

The rescue's SSH lets in the keys of an installed system and those in its own
ramdisk. The `init_boot` Denial publishes has none, so before the system is
installed this needs one that `image/init-boot --dev-access` made.

What is in `userdata` is lost, an installed Denial too. Do it with a copy of
the phone's own partitions (`efs`, `persist`, `devinfo`, `mfg_data`) on the
computer: they are on the same storage, and nobody can download them.

## Steps

From the rescue, with 60 GiB for Android and the rest for Denial:

```sh
./repartition root@10.77.71.2 plan 60
./repartition root@10.77.71.2 write 60
```

`write` keeps the old and the new table on the computer, checks that the phone
still has the old one, writes the backup table and then the primary, reads
both back, and puts the old ones back if they differ. Then it empties the
start of both partitions: an Android that still found its filesystem would go
on using it, past the end of its smaller partition. The phone finishes this by
itself when the connection breaks.

Then, in the bootloader (Power + Volume Down), see that it takes the table, and
empty Android's storage so that Android formats its smaller part:

```sh
fastboot getvar partition-size:denial
fastboot getvar partition-size:userdata
fastboot erase userdata
fastboot erase metadata
fastboot set_active a
fastboot reboot
```

Once Android has started, `fastboot set_active b` leads back to the rescue,
and the system goes to `denial`:

```sh
fastboot flash denial userdata.img
```

## The way back

`./repartition root@10.77.71.2 restore DIR` writes the old table again, from
the folder `write` named, and empties the start of `userdata`. Denial is gone
then. Erase `userdata` and `metadata` in the bootloader before Android starts.

It also repairs a table that is damaged or was written only by half, after it
compared the kept one with the partitions the kernel found at its start. So do
it before the phone restarts: the bootloader finds no partitions with such a
table, and nothing on that disk starts.

Google's bootloader image carries the partition tables too. Flashing it from
fastboot, as a factory image's `flash-all.sh` and Android's web installers do,
writes the old table: `denial` is gone. Android's own updates do not.

## What the bootloader expects

Read in the bootloader `ripcurrentpro-17.0-16433847`:

- It takes a table of up to 128 entries of 128 bytes with right checksums, and
  makes one with exactly as many entries as there are partitions, 34. The new
  table has 35.
- It reads the primary table only. A bad backup gives a warning, a bad primary
  leaves the disk without partitions. The bootloader itself is on other
  disks, and still starts.

Splitting, going back with and without an installed Denial, and repairing a
broken primary, a broken backup, both, and a half-written primary were tested
with this port's kernel and rescue in QEMU, on a disk of the phone's size. It
has not been written on a phone yet.
