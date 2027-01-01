#!/bin/bash
# Makes a hybrid ISO that starts from BIOS, from UEFI, and from UEFI with Secure Boot on.
# Usage: make_iso.sh <folder with boot/ and live/> <output.iso> <folder with the signed shim and GRUB>
# The signed GRUB for CDs looks for /.disk/info and then reads /boot/grub/grub.cfg.
set -euo pipefail
TREE="$1" OUT="$2" SIGNED="$3"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

mkdir -p "$TREE/.disk" "$TREE/boot/grub"
echo "Halal OS live" > "$TREE/.disk/info"
cp -r /usr/lib/grub/i386-pc "$TREE/boot/grub/"
grub-mkimage -O i386-pc-eltorito -p /boot/grub -o "$TREE/boot/grub/eltorito.img" biosdisk iso9660

# shim is signed by Microsoft and starts GRUB, which Debian signed; GRUB then checks the kernel
SHIM="$(find "$SIGNED" -name 'shimx64.efi.signed*' | sort | head -1)"
truncate -s 16M "$WORK/efi.img"
mkfs.vfat -n HALALEFI "$WORK/efi.img" > /dev/null
mmd -i "$WORK/efi.img" ::/EFI ::/EFI/BOOT
mcopy -i "$WORK/efi.img" "$SHIM" ::/EFI/BOOT/BOOTX64.EFI
mcopy -i "$WORK/efi.img" "$SIGNED/gcdx64.efi.signed" ::/EFI/BOOT/grubx64.efi
mcopy -i "$WORK/efi.img" "$SIGNED"/mmx64.efi* ::/EFI/BOOT/mmx64.efi

xorriso -as mkisofs -r -J -joliet-long -V HALALOS -o "$OUT" \
    --grub2-mbr /usr/lib/grub/i386-pc/boot_hybrid.img -partition_offset 16 --mbr-force-bootable \
    -append_partition 2 0xef "$WORK/efi.img" -appended_part_as_gpt \
    -c /boot/boot.cat -b /boot/grub/eltorito.img -no-emul-boot -boot-load-size 4 -boot-info-table --grub2-boot-info \
    -eltorito-alt-boot -e '--interval:appended_partition_2:all::' -no-emul-boot \
    "$TREE"
