#!/bin/sh
# First-boot branding and serial console setup for $udo-N0tepad guests.
set -e
HOSTNAME_VALUE="${1:-udo}"
echo "$HOSTNAME_VALUE" > /etc/hostname
hostname "$HOSTNAME_VALUE" || true
if ! grep -q "$HOSTNAME_VALUE" /etc/hosts; then
  echo "127.0.1.1 $HOSTNAME_VALUE" >> /etc/hosts
fi
mkdir -p /etc/udo-notepad
cat > /etc/udo-notepad/release <<'EOF'
$udo-N0tepad guest
Debian nocloud, serial console ttyS0
EOF
if [ -f /etc/default/grub ]; then
  if ! grep -q 'console=ttyS0' /etc/default/grub; then
    sed -i 's/^GRUB_CMDLINE_LINUX_DEFAULT=.*/GRUB_CMDLINE_LINUX_DEFAULT="console=tty0 console=ttyS0,115200n8"/' /etc/default/grub || true
    sed -i 's/^GRUB_CMDLINE_LINUX=.*/GRUB_CMDLINE_LINUX="console=ttyS0,115200n8"/' /etc/default/grub || true
    update-grub || true
  fi
fi
systemctl enable serial-getty@ttyS0.service >/dev/null 2>&1 || true
systemctl start serial-getty@ttyS0.service >/dev/null 2>&1 || true
if ! id udo >/dev/null 2>&1; then
  useradd -m -s /bin/bash -G sudo udo
fi
if command -v growpart >/dev/null 2>&1; then
  growpart /dev/vda 1 || true
  resize2fs /dev/vda1 || true
fi
touch /etc/udo-notepad/provisioned
echo "provisioned $HOSTNAME_VALUE"
