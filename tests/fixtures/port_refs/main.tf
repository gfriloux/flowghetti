# `port`, `port_range` and `protocol` given as `var.*` / `local.*` references
# must resolve like every other flow attribute.
variable "https" {
  default = 443
}

variable "pasv_hi" {
  default = 10100
}

variable "dns_proto" {
  default = "udp"
}

locals {
  pasv_lo  = 10000
  dns_port = var.dns
  ssh      = { from = 22, to = 2222 }
}

variable "dns" {
  default = 53
}

#tfsec:ignore:aws-ec2-no-public-ingress-sgr
module "glow_with_the_flow" {
  source = "../../"

  vpc = "vpc-0cda00644e0506968"

  ressources = {
    app = { name = "app", type = "ec2" }
  }

  flows = {
    internet_to_app_https = { from_cidr = ["0.0.0.0/0"], to = "app", port = var.https },
    internet_to_app_pasv  = { from_cidr = ["0.0.0.0/0"], to = "app", port_range = { from = local.pasv_lo, to = var.pasv_hi } },
    internet_to_app_dns   = { from_cidr = ["0.0.0.0/0"], to = "app", port = local.dns_port, protocol = var.dns_proto },
    internet_to_app_ssh   = { from_cidr = ["0.0.0.0/0"], to = "app", port_range = local.ssh }
  }
}
