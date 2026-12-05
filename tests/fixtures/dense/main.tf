module "glow" {
  source = "../../"

  vpc = "vpc-dense"

  ressources = {
    pubalb   = { name = "public-alb", type = "alb" },
    intnlb   = { name = "internal-nlb", type = "nlb" },
    web1     = { name = "web-1", type = "ec2" },
    web2     = { name = "web-2", type = "ec2" },
    api      = { name = "api", type = "ecs" },
    worker   = { name = "worker", type = "ecs" },
    auth     = { name = "auth", type = "ec2" },
    search   = { name = "search", type = "ec2" },
    cache    = { name = "cache", type = "ec2" },
    queue    = { name = "queue", type = "ec2" },
    maindb   = { name = "main-db", type = "rds" },
    authdb   = { name = "auth-db", type = "rds" },
    bastion  = { name = "bastion", type = "ec2" },
    monitor  = { name = "monitoring", type = "ec2" },
    thumbs   = { name = "thumbnailer", type = "lambda" },
  }

  flows = {
    world_to_pubalb_https = { from_cidr = ["0.0.0.0/0"], to = "pubalb", port = 443 },
    office_to_pubalb_alt  = { from_cidr = local.office_cidr, to = "pubalb", port = 8443 },
    office_to_bastion_ssh = { from_cidr = local.office_cidr, to = "bastion", port = 22 },
    vpn_to_bastion_ssh    = { from_cidr = local.vpn_cidr, to = "bastion", port = 22 },
    vpn_to_monitor_https  = { from_cidr = local.vpn_cidr, to = "monitor", port = 443 },
    partner_to_intnlb     = { from_cidr = local.partner_cidr, to = "intnlb", port = 443 },

    pubalb_to_web1 = { from = "pubalb", to = "web1", port = 8080 },
    pubalb_to_web2 = { from = "pubalb", to = "web2", port = 8080 },
    web1_to_intnlb = { from = "web1", to = "intnlb", port = 443 },
    web2_to_intnlb = { from = "web2", to = "intnlb", port = 443 },
    intnlb_to_api  = { from = "intnlb", to = "api", port = 8443 },

    web1_to_cache = { from = "web1", to = "cache", port = 6379 },
    web2_to_cache = { from = "web2", to = "cache", port = 6379 },
    web1_to_auth  = { from = "web1", to = "auth", port = 8443 },
    web2_to_auth  = { from = "web2", to = "auth", port = 8443 },

    api_to_maindb    = { from = "api", to = "maindb", port = 5432 },
    api_to_cache     = { from = "api", to = "cache", port = 6379 },
    api_to_queue     = { from = "api", to = "queue", port = 5672 },
    api_to_queue_mgt = { from = "api", to = "queue", port = 15672 },
    api_to_search    = { from = "api", to = "search", port = 9200 },
    api_to_search_tr = { from = "api", to = "search", port = 9300 },
    api_to_auth      = { from = "api", to = "auth", port = 8443 },
    api_to_thumbs    = { from = "api", to = "thumbs", port = 443 },

    worker_to_queue  = { from = "worker", to = "queue", port = 5672 },
    worker_to_maindb = { from = "worker", to = "maindb", port = 5432 },
    worker_to_search = { from = "worker", to = "search", port = 9200 },
    worker_to_cache  = { from = "worker", to = "cache", port = 6379 },
    worker_to_api    = { from = "worker", to = "api", port = 8443 },
    worker_to_smtp   = { from = "worker", to_cidr = local.smtp_cidr, port = 587 },

    auth_to_authdb = { from = "auth", to = "authdb", port = 5432 },
    auth_to_cache  = { from = "auth", to = "cache", port = 6379 },
    auth_to_ldap   = { from = "auth", to_cidr = local.office_cidr, port = 636 },

    thumbs_to_maindb = { from = "thumbs", to = "maindb", port = 5432 },
    thumbs_to_world  = { from = "thumbs", to_cidr = ["0.0.0.0/0"], port = 443 },

    bastion_to_web1   = { from = "bastion", to = "web1", port = 22 },
    bastion_to_web2   = { from = "bastion", to = "web2", port = 22 },
    bastion_to_auth   = { from = "bastion", to = "auth", port = 22 },
    bastion_to_search = { from = "bastion", to = "search", port = 22 },
    bastion_to_maindb = { from = "bastion", to = "maindb", port = 5432 },
    bastion_to_authdb = { from = "bastion", to = "authdb", port = 5432 },

    monitor_to_web1   = { from = "monitor", to = "web1", port = 9100 },
    monitor_to_web2   = { from = "monitor", to = "web2", port = 9100 },
    monitor_to_auth   = { from = "monitor", to = "auth", port = 9100 },
    monitor_to_search = { from = "monitor", to = "search", port = 9100 },
    monitor_to_cache  = { from = "monitor", to = "cache", port = 9100 },
    monitor_to_queue  = { from = "monitor", to = "queue", port = 9100 },
    monitor_to_api    = { from = "monitor", to = "api", port = 9102 },
    monitor_to_worker = { from = "monitor", to = "worker", port = 9102 },
    monitor_to_maindb = { from = "monitor", to = "maindb", port = 9187 },
    monitor_to_world  = { from = "monitor", to_cidr = ["0.0.0.0/0"], port = 0, protocol = "all" },
  }
}

locals {
  office_cidr  = ["198.51.100.0/24"]
  vpn_cidr     = ["203.0.113.0/24"]
  partner_cidr = ["192.0.2.16/28"]
  smtp_cidr    = ["192.0.2.200/32"]

  flowghetti = {
    groups = {
      "Office" = ["local.office_cidr"]
      "VPN"    = ["local.vpn_cidr"]
    }
  }
}
