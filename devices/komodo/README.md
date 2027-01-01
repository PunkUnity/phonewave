# Google Pixel 9 Pro XL (komodo)

Google Tensor G4 (zumapro), Mali-G715, 16 GB RAM, UFS. The shared Phonewave
image on linux-perpetua. Android stays on slot A, Denial runs from slot B.

The port runs on the phone, beside Android: the display, the touchscreen,
storage, USB, the battery, charging, brightness, Wi-Fi, vibration, the
flashlight and the four cameras work, and Bluetooth starts. So do the
speakers, automatic rotation and the light sensor, once the sound is switched
on ([Audio](#audio)), and a double tap wakes the screen. The modem starts and
reads the SIM, and has not been in a network yet ([Modem](#modem)). The
fingerprint sensor and suspend do not work yet.
[FEATURES.md](../../FEATURES.md) has the details.
Tested on one phone, board MP1.0.

The kernel replaces the bootloader's device tree with its own (FDT handoff).
It takes the memory from the bootloader's tree, so `vendor_kernel_boot` and
`dtbo` keep their stock contents. The handoff knows the production boards, MP
and PVT 1.0; on any other board the kernel boots the bootloader's tree.
`fastboot getvar hw-revision` names the board.

Private inputs live in the vault,
`${PHONEWAVE_VAULT:-/mnt/development/denial-os/device-vault}/komodo`:

- `stock/boot.img`, with `SHA256SUMS`: the boot image of the tested release,
  GrapheneOS 2026122600, the template of the header and footer.
- `firmware/tail/`, with `SHA256SUMS`, laid out as the tail's `firmware/`:
  `arm/mali/arch11.8/mali_csffw.bin` from linux-firmware.
- `braun/braun`, with `SHA256SUMS`: `services/camera/braun` of this branch,
  built for aarch64. See [Cameras](#cameras).
- `modem/{dmail,rfsd,shannon-rf}`, with `SHA256SUMS`: `services/modem` of this
  branch, built for aarch64. See [Modem](#modem).
- `boot/`: the built images.

`boot/build-boot.sh N [--name NAME]` packs kernel release N into
`boot-NAME.img`: the kernel as legacy LZ4, as the stock image carries it, and
the tail in the page after it. The early userspace is the shared
`init_boot.img` (`image/init-boot`).

The Wi-Fi, Bluetooth and haptics firmware is not packed. The kernel reads it
from the vendor partition of the Android on slot A, read-only, as
`boot/tail/stock-firmware.conf` lists it (`image/stock-firmware`). The phone
starts without it too, only without those three.

## Partitions

- `boot_b`, `init_boot_b` and `userdata` hold Denial. `dtbo_b`,
  `vendor_boot_b` and `vendor_kernel_boot_b` hold the tested release's own
  images: an installer that only fills slot A leaves older ones there.
- Never write an `_a` partition, and never write vbmeta, bootloader,
  firmware, modem, efs, persist or calibration partitions.
- Never lock the bootloader while anything but an official system is
  installed.
- `userdata` is shared by both slots. Starting Android on slot A over Denial's
  `userdata` erases the install, or asks for a factory reset that does. To
  keep both, give Denial a partition of its own: [Beside Android](#beside-android).
- An Android update writes slot B. Turn updates off on slot A.
- The way back is Android on slot A: `fastboot set_active a`.

## Battery

The charger takes its input limit from the USB-C port and picks the voltage by
the battery's temperature: 4.48 V from 10 to 46 C, 4.2 V outside that, and no
charging below 0 C and from 48 C, at 0.5C at most. The driver is built in, so
the rescue charges this way too.

There is no system sleep yet, so the phone stays awake with the screen off.
Three things lower what it uses then: the cores have their deep idle state
(C2), the scheduler knows what each core costs, with the values of this phone's
package, and the display driver takes the memory interface from 2028 down to
421 MHz. How much they save together is not measured on this phone yet. Turn C2
(`cpuidle/state1`) off on every core around a system sleep: a Pixel 9a did not
wake up again with it.

## Wi-Fi and Bluetooth

The BCM4390, revision b1, on PCIe and a UART. Its firmware asks for version 3
of the join parameters, which brcmfmac does not know upstream: it scans there
and refuses every connect. The kernel branch adds that version.
`radio-addr-bluetooth` gives the Bluetooth side its address.

## Modem

An S5400, on PCIe. linux-perpetua's `shannon` driver starts it, dmail talks to
it over SIT, and rfsd serves it its files, as on the Pixel 6 and 7. None of its
files are packed. `firmware/google/zumapro-modem/` in the tail links to them:

- its image, in the modem partition of the Android on slot A;
- its calibration, in efs and modem_userdata, and its signature, in persist.
  These are F2FS and nothing can replace them: they are mounted read-only,
  each through a read-only loop device. What the modem writes goes to a copy
  in `/var/lib/rfsd`;
- the radio configuration. The image has one for each kind of board, and
  `shannon-rf` picks this board's before the start.

The carrier files are in the vendor partition, `firmware/carrierconfig`.

On the phone the modem is up within three seconds, takes its calibration and
the carrier's settings, reads the SIM and switches the radio on. It has not
registered in a network yet: that needs a SIM with a live plan. 5G is off.

Nothing starts the modem at boot yet. By hand, with a SIM in the tray:

```sh
sudo systemctl start dmail
journalctl -u komodo-modem -u dmail -u 'rfsd@*' -f
```

It starts once per boot of the phone; the kernel refuses a second start. A
start that hangs or resets the phone leaves `/var/lib/komodo-modem/starting`,
and the modem is not started again until that file is removed. The modem's logs
can hold the phone's IMEI: do not post them as they are.

The tray is the modem's first stack and the eSIM its second. Calls need the
audio side, which is missing. So are GNSS, which runs inside the modem, and
crash dumps.

## Audio

The sound hardware is the Pixel 6's: the always-on compute (AoC) mixes what
the phone plays into two CS35L41 amplifiers on its TDM_0, the top one (also
the earpiece, the left channel) and the bottom one (the right), and records
the microphones. The kernel's card is "Pixel 9 Pro XL" (id XL), and the
profile `services/audio/ucm/ucm2/Google/zumapro/Pixel-9-Pro-XL/`.

This AoC drops what was written before a stream starts, so every playback
stayed silent up to 7.4.0-devices12. The sound driver waits for the start
since devices13: both speakers play, the microphones hear them, and apps have
sound and volume.

Nothing starts the AoC until `/var/lib/komodo-sound/on` exists:

```sh
sudo mkdir -p /var/lib/komodo-sound
sudo touch /var/lib/komodo-sound/on
sudo systemctl start komodo-sound
```

From then on `komodo-sound.service` starts it at boot. It runs once per boot
of the phone: its firmware stays locked in memory, and the kernel refuses a
second start. A start that hangs or resets the phone leaves
`/var/lib/komodo-sound/starting`, and it is not started again until that file
is removed.

The amplifiers play only through Cirrus's speaker protection, on their DSPs,
with this phone's factory calibration from persist's `audio/speaker.cal`.
`cs35l41-protection` sets that up as the card comes, from the tail's
`cs35l41-protection.conf`, at stock's levels at most. Until both amplifiers
read the calibration back they are muted, `/run/komodo-speakers/ready` is
missing and the profile offers no speakers. The amplifiers stay awake, as
the protection does not survive their hibernation. The boost converters'
peak current is 2.5 A, below stock's 3.5 A.

There is no earpiece profile, as stock's handset path plays past the
protection, and no sound in calls.

The AoC's firmware and Cirrus's files come from the phone's own vendor
partition (`stock-firmware.conf`) and are in no repository.

The image's `cs35l41-protection` cannot keep the amplifiers awake yet, and its
`alsa-ucm-phonewave` does not have this card. Until they do, the tail brings
both from this branch: a drop-in starts its `libexec/cs35l41-protection`, and
`komodo-ucm.service` puts the profile beside the image's in
`/run/komodo-ucm2`, where the user's sound services then look.

## Sensors

The sensors hang off the AoC as well, which runs Google's USF sensor
framework: no AoC, no sensors. steinerd (`services/sensors/steinerd`) loads
the sensor registry into it, `steinerd/usf/registry` in the tail, and offers
the accelerometer, which turns the screen, gyroscope, compass, light,
proximity and barometer on D-Bus. On the phone the AoC offers 40 sensors, the
screen turns with the phone and the light sensor follows the room.

The registry is the stock one, read from the phone's own vendor partition,
with the phone's factory calibration from persist, and is in no repository.
Stock's scripts also hand the touchscreen to the AoC, for its gestures on a
dark screen. `komodo-sensors.service` leaves that out of the copy steinerd
loads, in `/run/komodo-sensors`: the kernel drives the touchscreen alone.

Automatic rotation starts turned off in Denial: the quick tile turns it on.

## Double tap

While the panel is off, the touch controller's firmware looks for taps on its
own, and the driver (`synaptics_tcm`) wakes the screen on the second within
half a second. Its limits for a tap are close to the stock system's.

## Cameras

The main camera is a Samsung S5KGNK, the ultrawide, the telephoto and the front
one are Sony IMX858. All four end at the Tensor G4's own receiver, which
`gs201-csis` drives, and braun makes the pictures. The main and the ultrawide
camera focus. The telephoto and the front one have no focus driver yet, and
neither has the stabilizer. Lens shading is measured on this phone. The colour
matrices are those of related sensors and there is no white balance table yet,
so a warm lamp comes out more neutral than on Android. `braun/contrast` gives
the pictures deeper darks than braun's own curve.

The image's braun does not know this receiver and these sensors yet. The tail
brings the one from this branch in `libexec/`, and a drop-in for
`braun.service` starts it. Both go once the image's own has the support.

The kernel needs five files with Google's settings for the sensors and the
receiver. They are not ours to give away, so they are in no download. Each
owner makes them once from the camera library in the phone's vendor partition,
on a computer with Python 3, `unzip` and `debugfs` (e2fsprogs), with the
extractor of omamobile:

```sh
base=https://raw.githubusercontent.com/omamobile/omamobile/f3aeb4b79a40a16c2b2f149f56b83c21af7ddb7c/tools
curl -fsSLO "$base/extract-camera-data"
curl -fsSLO "$base/camera-requirements.txt"
python3 -m venv env && . env/bin/activate
pip install --require-hashes --only-binary :all: -r camera-requirements.txt
scp USER@10.77.71.2:/run/stock-firmware/vendor/apex/com.google.pixel.camera.hal.apex .
devices/komodo/boot/camera-data extract-camera-data com.google.pixel.camera.hal.apex camera-files
```

They go to `/usr/lib/firmware/updates/google/zumapro-camera/` on the phone,
where updates leave them alone. Without them the phone starts as usual and has
no cameras.

## Installing

Slot A needs an Android that starts, and both slots the same bootloader. From
the bootloader (Power + Volume Down, held from power-off until its menu
appears), with `dtbo`, `vendor_boot` and `vendor_kernel_boot` from the tested
release:

```sh
fastboot flash dtbo_b dtbo.img
fastboot flash vendor_boot_b vendor_boot.img
fastboot flash vendor_kernel_boot_b vendor_kernel_boot.img
fastboot flash boot_b boot-NAME.img
fastboot flash init_boot_b init_boot.img
fastboot set_active b
fastboot reboot
```

With no Phonewave root on `userdata` the phone stops in the rescue, whose
fastboot takes the root, and then the SSH key:

```sh
fastboot flash userdata userdata.img
fastboot flash ssh-key ~/.ssh/id_ed25519.pub
fastboot reboot
```

Leave the cable in from before the start: the rescue has no Type-C driver,
and USB may not come back after unplugging.

The bootloader tries slot B three times and then starts slot A, whose Android
may erase the install. `fastboot set_active b` gives three new tries;
`slot-success` ends the count once Denial has run without a failed service.
`ssh 10.77.71.2` reaches the phone over USB. A volume key held while
it starts stops it in the rescue.

## Beside Android

Optional: the steps above need none of this. On a phone that has a partition named
`denial`, Denial goes there and leaves `userdata` to Android, and neither erases
the other: `fastboot flash denial userdata.img` in place of `userdata`. The rest
of the installation is the same.

[denial-pixel-9-pro-xl](https://github.com/PunkUnity/denial-pixel-9-pro-xl) says how
to make that partition, by hand or with a script.

Each system keeps one slot. Denial updates itself in its partition. An Android
update writes slot B, so it replaces Denial's five images there, never its
data:

1. Install Android's full update from its recovery (`adb sideload`), let
   Android start and finish it, then install the same one again. The first
   goes to slot B, the second to slot A, and both slots have the same
   bootloader.
2. Write the five images to slot B again, `dtbo`, `vendor_boot` and
   `vendor_kernel_boot` from the new release once the kernel is tested with
   it, and `fastboot set_active b`.

## Credits

Most of the kernel's support for this phone is the work of W4HO, marksikorsky,
Brett-Michael Green, Derek Ross and others in
[linux-omamobile](https://github.com/omamobile/linux-omamobile), and of Luisyr
in [komodo-postmarketos](https://github.com/luisyr1/komodo-postmarketos), the
first Linux on this phone. Each commit names its author and its source.
den-kloot added the cores' idle state and their energy values, and marksikorsky
measured what the slower memory saves.

The modem builds on coffeecode's start of the Pixel 7 Pro's in
denialwm/phonewave#67 and on W4HO's PCIe support. Magnus Eickhoff and
marksikorsky had the same modem running in Omamobile, on a Pixel 10a and on
this phone, and showed the way.

The sound runs on linux-perpetua's own AoC support, written for the Pixel 6.
W4HO found what differs on the Tensor G4, marksikorsky described this phone's
amplifiers and its AoC, and Lef fixed the amplifiers' chip selects.

The cameras build on coffeecode's support for Google's receiver in braun
(denialwm/phonewave#72). For [Omamobile](https://github.com/omamobile/omamobile),
marksikorsky measured the lens shading and Magnus Eickhoff the matrix of the
main camera's sibling. Martin Farias brought the IMX766's matrix to
`devices/ai2202`.
