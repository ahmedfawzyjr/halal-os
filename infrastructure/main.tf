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
    source_ips = ["0.0.0.0/0", "::/0"]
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
  rule {
    direction  = "in"
    protocol   = "tcp"
    port       = "8080"
    source_ips = ["10.10.0.0/16"]
  }
  rule {
    direction  = "in"
    protocol   = "tcp"
    port       = "8082"
    source_ips = ["10.10.0.0/16"]
  }
}

resource "hcloud_volume" "cloud_backups" {
  name      = "halal-cloud-backups"
  size      = 50
  location  = "fsn1"
  format    = "ext4"
  labels = {
    project = "halal-os"
    role    = "e2ee-backups"
  }
}

resource "hcloud_server" "cloud_sync_master" {
  name         = "halal-cloud-sync-master"
  image        = "debian-12"
  server_type  = "cx21"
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

  user_data = <<-EOF
              #!/bin/bash
              set -e
              apt-get update && apt-get install -y docker.io docker-compose ufw
              ufw default deny incoming
              ufw default allow outgoing
              ufw allow 22/tcp
              ufw allow 80/tcp
              ufw allow 443/tcp
              ufw --force enable
              EOF
}

resource "hcloud_volume_attachment" "backups_attach" {
  volume_id = hcloud_volume.cloud_backups.id
  server_id = hcloud_server.cloud_sync_master.id
  automount = true
}

output "server_ipv4" {
  value       = hcloud_server.cloud_sync_master.ipv4_address
  description = "Public IPv4 address of the Halal Cloud Sync server"
}
