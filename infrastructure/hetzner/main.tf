terraform {
  required_providers {
    hcloud = {
      source  = "hetznercloud/hcloud"
      version = "~> 1.45"
    }
  }
}

variable "hcloud_token" {
  type        = string
  description = "Hetzner Cloud API Token"
  sensitive   = true
}

variable "domain" {
  type        = string
  description = "Name that points to the server, for its HTTPS certificate"
}

variable "ssh_keys" {
  type        = list(string)
  description = "Names of the SSH keys in Hetzner Cloud"
}

variable "ssh_from" {
  type        = list(string)
  description = "Networks that may open SSH"
}

variable "server_type" {
  type    = string
  default = "cx23"
}

provider "hcloud" {
  token = var.hcloud_token
}

resource "hcloud_network" "halal_private" {
  name     = "halal-os-private-net"
  ip_range = "10.10.0.0/16"
}

resource "hcloud_network_subnet" "halal_services" {
  network_id   = hcloud_network.halal_private.id
  type         = "cloud"
  network_zone = "eu-central"
  ip_range     = "10.10.1.0/24"
}

resource "hcloud_firewall" "halal_fw" {
  name = "halal-os-firewall"

  rule {
    direction  = "in"
    protocol   = "tcp"
    port       = "22"
    source_ips = var.ssh_from
  }
  rule {
    direction  = "in"
    protocol   = "tcp"
    port       = "80"
    source_ips = ["0.0.0.0/0", "::/0"]
  }
  rule {
    direction  = "in"
    protocol   = "tcp"
    port       = "443"
    source_ips = ["0.0.0.0/0", "::/0"]
  }
}

resource "hcloud_volume" "cloud_backups" {
  name     = "halal-cloud-backups"
  size     = 50
  location = "fsn1"
  format   = "ext4"
  labels = {
    project = "halal-os"
    role    = "e2ee-backups"
  }
}

resource "hcloud_server" "cloud_sync_master" {
  name         = "halal-cloud-sync-master"
  image        = "debian-13"
  server_type  = var.server_type
  ssh_keys     = var.ssh_keys
  location     = "fsn1"
  firewall_ids = [hcloud_firewall.halal_fw.id]

  labels = {
    project = "halal-os"
    role    = "sync-microservice"
  }

  network {
    network_id = hcloud_network.halal_private.id
    ip         = "10.10.1.10"
  }

  public_net {
    ipv4_enabled = true
    ipv6_enabled = true
  }

  user_data = templatefile("${path.module}/../cloud-init.yaml.tftpl", {
    domain = var.domain
    device = "/dev/disk/by-id/scsi-0HC_Volume_${hcloud_volume.cloud_backups.id}"
  })

  depends_on = [hcloud_network_subnet.halal_services]
}

resource "hcloud_volume_attachment" "backups_attach" {
  volume_id = hcloud_volume.cloud_backups.id
  server_id = hcloud_server.cloud_sync_master.id
  automount = false # cloud-init mounts it
}

output "server_ipv4" {
  value       = hcloud_server.cloud_sync_master.ipv4_address
  description = "Public IPv4 address of the Halal Cloud Sync server"
}
