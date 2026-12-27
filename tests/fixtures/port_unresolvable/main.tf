# A `port`, `port_range` bound or `protocol` that cannot be resolved must not
# be replaced by a made-up value (`0`, `tcp`): the port degrades to "no port"
# and the protocol keeps its reference, each with a warning on stderr.
variable "pasv_hi" {
  default = 10100
}

#tfsec:ignore:aws-ec2-no-public-ingress-sgr
module "glow_with_the_flow" {
  source = "../../"

  vpc = "vpc-0cda00644e0506968"

  ressources = {
    app = { name = "app", type = "ec2" }
  }

  flows = {
    internet_to_app_port  = { from_cidr = ["0.0.0.0/0"], to = "app", port = var.undeclared, protocol = "udp" },
    internet_to_app_range = { from_cidr = ["0.0.0.0/0"], to = "app", port_range = { from = data.aws_ssm_parameter.lo.value, to = var.pasv_hi } },
    internet_to_app_proto = { from_cidr = ["0.0.0.0/0"], to = "app", port = 8080, protocol = var.proto }
  }
}
