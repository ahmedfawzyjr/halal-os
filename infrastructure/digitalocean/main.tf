terraform {
  required_providers {
    digitalocean = {
      source  = "digitalocean/digitalocean"
      version = "~> 2.40"
    }
  }
}

variable "do_token" {
  type        = string
  description = "DigitalOcean API token"
  sensitive   = true
}

variable "domain" {
  type        = string
  description = "Name that points to the server, for its HTTPS certificate"
}

variable "ssh_keys" {
  type        = list(string)
  description = "Fingerprints of the SSH keys in DigitalOcean"
}

variable "ssh_from" {
  type        = list(string)
  description = "Networks that may open SSH"
}

variable "region" {
  type    = string
  default = "fra1"
}

variable "size" {
  type    = string
  default = "s-2vcpu-4gb"
}

provider "digitalocean" {
  token = var.do_token
}

resource "digitalocean_volume" "data" {
  name                    = "halal-cloud-data"
  region                  = var.region
  size                    = 50
  initial_filesystem_type = "ext4"
}

resource "digitalocean_droplet" "cloud" {
  name     = "halal-cloud"
  image    = "debian-13-x64"
  size     = var.size
  region   = var.region
  ssh_keys = var.ssh_keys
  user_data = templatefile("${path.module}/../cloud-init.yaml.tftpl", {
    domain = var.domain
    device = "/dev/disk/by-id/scsi-0DO_Volume_${digitalocean_volume.data.name}"
  })
}

resource "digitalocean_volume_attachment" "data" {
  droplet_id = digitalocean_droplet.cloud.id
  volume_id  = digitalocean_volume.data.id
}

resource "digitalocean_firewall" "cloud" {
  name        = "halal-cloud"
  droplet_ids = [digitalocean_droplet.cloud.id]

  inbound_rule {
    protocol         = "tcp"
    port_range       = "22"
    source_addresses = var.ssh_from
  }

  dynamic "inbound_rule" {
    for_each = ["80", "443"]
    content {
      protocol         = "tcp"
      port_range       = inbound_rule.value
      source_addresses = ["0.0.0.0/0", "::/0"]
    }
  }

  dynamic "outbound_rule" {
    for_each = ["tcp", "udp"]
    content {
      protocol              = outbound_rule.value
      port_range            = "1-65535"
      destination_addresses = ["0.0.0.0/0", "::/0"]
    }
  }
}

output "server_ipv4" {
  value       = digitalocean_droplet.cloud.ipv4_address
  description = "Point the domain to this address"
}
