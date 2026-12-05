# One resource per type that has an AWS icon in the draw.io export, plus one
# unknown type (rendered as a plain box). Chained so the layout spreads them.
module "glow" {
  source = "../../"

  vpc = "vpc-icones"

  ressources = {
    r01 = { name = "alb", type = "alb" },
    r02 = { name = "nlb", type = "nlb" },
    r03 = { name = "clb", type = "clb" },
    r04 = { name = "gwlb", type = "gwlb" },
    r05 = { name = "lb", type = "lb" },
    r06 = { name = "ec2", type = "ec2" },
    r07 = { name = "ecs", type = "ecs" },
    r08 = { name = "fargate", type = "fargate" },
    r09 = { name = "eks", type = "eks" },
    r10 = { name = "lambda", type = "lambda" },
    r11 = { name = "rds", type = "rds" },
    r12 = { name = "aurora", type = "aurora" },
    r13 = { name = "dynamodb", type = "dynamodb" },
    r14 = { name = "elasticache", type = "elasticache" },
    r15 = { name = "mainframe", type = "mainframe" },
  }

  flows = {
    f01 = { from = "r01", to = "r02", port = 443 },
    f02 = { from = "r02", to = "r03", port = 443 },
    f03 = { from = "r03", to = "r04", port = 443 },
    f04 = { from = "r04", to = "r05", port = 443 },
    f05 = { from = "r05", to = "r06", port = 8080 },
    f06 = { from = "r06", to = "r07", port = 8080 },
    f07 = { from = "r07", to = "r08", port = 8080 },
    f08 = { from = "r08", to = "r09", port = 8080 },
    f09 = { from = "r09", to = "r10", port = 8080 },
    f10 = { from = "r10", to = "r11", port = 5432 },
    f11 = { from = "r11", to = "r12", port = 5432 },
    f12 = { from = "r12", to = "r13", port = 5432 },
    f13 = { from = "r13", to = "r14", port = 6379 },
    f14 = { from = "r14", to = "r15", port = 22 },
    f15 = { from_prefix_list = [data.aws_ec2_managed_prefix_list.cf.id], to = "r01", port = 443 },
    f16 = { from_cidr = data.aws_vpc.peer.cidr_block, to = "r01", port = 443 },
  }
}
