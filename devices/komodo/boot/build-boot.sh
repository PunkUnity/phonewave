#!/bin/zsh
# Build the Pixel 9 Pro XL's boot image: the kernel, then the filesystem
# image/boot-tail packs with its modules and the firmware the image does not
# carry. The early userspace is the shared init_boot image of
# image/init-boot; no device access.
# Usage: build-boot.sh N [--name NAME] [BUILD-OPTIONS...]
#   (release <version>-devicesN-komodo, built unless it exists; writes the
#   vault's boot/boot-NAME.img, NAME defaulting to N)
set -eu -o pipefail
N=${1:?number}
shift
NAME=$N
[[ ${1:-} == --name ]] && { NAME=${2:?name}; shift 2 }
P=${PERPETUA_BUILD:-/mnt/development/denial-os/linux-perpetua-build}
V=${PHONEWAVE_VAULT:-/mnt/development/denial-os/device-vault}/komodo
K=${PHONEWAVE_KERNEL:-/mnt/development/denial-os/linux-perpetua}
HERE=${0:A:h}
# The boot image of the tested release, the template of the header and the AVB
# footer, checked against the vault's stock/SHA256SUMS.
TEMPLATE=$V/stock/boot.img
OUT=$P/releases/devices-$N-komodo
# Vault images are never rewritten: a name is used once.
[[ ! -e $V/boot/boot-$NAME.img ]] || { echo "boot-$NAME.img is already in the vault; take a new name" >&2; exit 1 }
(cd $V/stock && sha256sum -c --quiet SHA256SUMS)
[[ -e $OUT/manifest.json ]] || $P/tools/devices-build komodo $N "$@"
REL=$(python3 -c 'import json, sys; print(json.load(open(sys.argv[1]))["release"])' $OUT/manifest.json)

T=$(mktemp -d)
trap 'rm -rf $T' EXIT
# The GPU's firmware from linux-firmware, and tail/: which files the phone's own
# vendor partition gives the kernel.
(cd $V/firmware/tail && sha256sum -c --quiet SHA256SUMS)
mkdir -p $T/device/firmware
cp -a $HERE/tail/. $T/device/
(cd $V/firmware/tail && find . -type f ! -name SHA256SUMS -print0 | cpio -0 -pdm --quiet $T/device/firmware)
# The camera service of this branch, until the image's own knows these cameras
# (tail/systemd/system/braun.service.d).
(cd $V/braun && sha256sum -c --quiet SHA256SUMS)
install -Dm755 $V/braun/braun $T/device/libexec/braun
mkdir -p $T/device/libexec/braun-sensors
cp ${HERE:h:h:h}/services/camera/braun/sensors/*.toml $T/device/libexec/braun-sensors/
# The modem service of this branch, for the same reason (dmail.service.d and
# rfsd@.service.d).
(cd $V/modem && sha256sum -c --quiet SHA256SUMS)
install -m755 $V/modem/{dmail,rfsd,shannon-rf} $T/device/libexec/
install -m755 ${HERE:h:h:h}/services/modem/dmail/packaging/modem-setup $T/device/libexec/
# The speakers' protection and the sound card's profile of this branch, for the
# same reason (cs35l41-protection@.service.d and komodo-ucm.service).
install -m755 ${HERE:h:h:h}/services/audio/cs35l41-protection/cs35l41-protection $T/device/libexec/
UCM=${HERE:h:h:h}/services/audio/ucm/ucm2
install -Dm644 -t $T/device/ucm2/Google/zumapro/Pixel-9-Pro-XL $UCM/Google/zumapro/Pixel-9-Pro-XL/HiFi.conf
install -Dm644 -t $T/device/ucm2/conf.d/gs101 "$UCM/conf.d/gs101/Pixel 9 Pro XL.conf"
${HERE:h:h:h}/image/boot-tail $OUT $T/device $T/tail.erofs

mkdir -p $V/boot
cd $V/boot
[[ -e kernel-Image-$N ]] || cp $OUT/artifacts/Image kernel-Image-$N
cmp -s kernel-Image-$N $OUT/artifacts/Image || { echo "kernel-Image-$N differs from release $N" >&2; exit 1 }
# The kernel as legacy LZ4, as the stock image carries it.
$K/devices/boot/android-gki boot $TEMPLATE kernel-Image-$N $T/boot.img --lz4 --tail $T/tail.erofs > /dev/null
mv $T/boot.img boot-$NAME.img
sha256sum boot-$NAME.img >> SHA256SUMS
echo "built boot-$NAME.img ($REL)"
