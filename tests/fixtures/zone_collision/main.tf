# A named zone whose name equals a derived VPC zone id ("vpc_" + "myvpc").
locals {
  flowghetti = {
    groups = { "vpc_myvpc" = ["local.office_cidr"] }
  }
  office_cidr = ["203.0.113.0/24"]
}

module "glow" {
  source     = "x"
  vpc        = "myvpc"
  ressources = { app = { name = "app", type = "ec2" } }
  flows = {
    office = { from_cidr = local.office_cidr, to = "app", port = 443, protocol = "tcp" }
  }
}
