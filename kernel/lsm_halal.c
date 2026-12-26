/*
 * Halal OS LSM & Telemetry Privacy Shield (Dual-Mode: Built-in LSM or Loadable .ko)
 *
 * Built-in mode (CONFIG_SECURITY_HALAL=y):
 *   Registers standard LSM socket_connect hook + securityfs controls.
 * Loadable module mode (make -C kernel -> lsm_halal.ko):
 *   Registers Netfilter NF_INET_LOCAL_OUT hook + securityfs controls with full
 *   cleanup on rmmod.
 *
 * Runtime control under /sys/kernel/security/halal_lsm/:
 *   - blocked_ips  (write: add blocked IPv4 address)
 *   - khushu_mode  (write: 0/1 flag)
 *   - stats        (read-only: atomic blocked connection counters)
 */

#define pr_fmt(fmt) "halal_lsm: " fmt

#include <linux/atomic.h>
#include <linux/fs.h>
#include <linux/in.h>
#include <linux/in6.h>
#include <linux/inet.h>
#include <linux/init.h>
#include <linux/ip.h>
#include <linux/ipv6.h>
#include <linux/kernel.h>
#include <linux/list.h>
#include <linux/module.h>
#include <linux/mutex.h>
#include <linux/netfilter.h>
#include <linux/netfilter_ipv4.h>
#include <linux/netfilter_ipv6.h>
#include <linux/rculist.h>
#include <linux/rcupdate.h>
#include <linux/security.h>
#include <linux/skbuff.h>
#include <linux/slab.h>
#include <linux/socket.h>
#include <linux/uaccess.h>
#include <linux/version.h>
#include <net/ipv6.h>
#include <net/net_namespace.h>
#ifndef MODULE
#include <linux/lsm_hooks.h>
#endif

struct halal_blocked_v4 {
	__be32 addr;
	struct list_head list;
	struct rcu_head rcu;
};

struct halal_blocked_v6 {
	struct in6_addr addr;
	struct list_head list;
	struct rcu_head rcu;
};

static LIST_HEAD(halal_v4_list);
static LIST_HEAD(halal_v6_list);
static DEFINE_MUTEX(halal_list_lock);
static atomic64_t halal_blocked_v4_count = ATOMIC64_INIT(0);
static atomic64_t halal_blocked_v6_count = ATOMIC64_INIT(0);
static atomic_t halal_khushu_mode = ATOMIC_INIT(0);
static struct dentry *halal_secfs_dir;
static struct dentry *halal_secfs_stats;
static struct dentry *halal_secfs_khushu;
static struct dentry *halal_secfs_ips;

static int halal_add_ipv4(__be32 addr)
{
	struct halal_blocked_v4 *entry;

	entry = kzalloc(sizeof(*entry), GFP_KERNEL);
	if (!entry)
		return -ENOMEM;

	entry->addr = addr;
	mutex_lock(&halal_list_lock);
	list_add_rcu(&entry->list, &halal_v4_list);
	mutex_unlock(&halal_list_lock);
	return 0;
}

static bool halal_is_v4_blocked(__be32 addr)
{
	struct halal_blocked_v4 *entry;
	bool blocked = false;

	rcu_read_lock();
	list_for_each_entry_rcu(entry, &halal_v4_list, list) {
		if (entry->addr == addr) {
			blocked = true;
			break;
		}
	}
	rcu_read_unlock();
	return blocked;
}

static bool halal_is_v6_blocked(const struct in6_addr *addr)
{
	struct halal_blocked_v6 *entry;
	bool blocked = false;

	rcu_read_lock();
	list_for_each_entry_rcu(entry, &halal_v6_list, list) {
		if (ipv6_addr_equal(&entry->addr, addr)) {
			blocked = true;
			break;
		}
	}
	rcu_read_unlock();
	return blocked;
}

static ssize_t halal_stats_read(struct file *file, char __user *buf, size_t count, loff_t *ppos)
{
	char out[128];
	int len;

	len = scnprintf(out, sizeof(out),
			"blocked_v4=%lld\nblocked_v6=%lld\nkhushu_mode=%d\n",
			(long long)atomic64_read(&halal_blocked_v4_count),
			(long long)atomic64_read(&halal_blocked_v6_count),
			atomic_read(&halal_khushu_mode));
	return simple_read_from_buffer(buf, count, ppos, out, len);
}

static const struct file_operations halal_stats_fops = {
	.read = halal_stats_read,
	.llseek = default_llseek,
};

static ssize_t halal_khushu_write(struct file *file, const char __user *buf, size_t count, loff_t *ppos)
{
	char kbuf[8];
	size_t n = min_t(size_t, count, sizeof(kbuf) - 1);

	if (copy_from_user(kbuf, buf, n))
		return -EFAULT;
	kbuf[n] = '\0';
	atomic_set(&halal_khushu_mode, (kbuf[0] == '1') ? 1 : 0);
	return count;
}

static const struct file_operations halal_khushu_fops = {
	.write = halal_khushu_write,
	.llseek = default_llseek,
};

static ssize_t halal_blocked_ips_write(struct file *file, const char __user *buf, size_t count, loff_t *ppos)
{
	char kbuf[64];
	u8 ip_bytes[4];
	size_t n = min_t(size_t, count, sizeof(kbuf) - 1);

	if (copy_from_user(kbuf, buf, n))
		return -EFAULT;
	kbuf[n] = '\0';
	if (!in4_pton(kbuf, n, ip_bytes, '\n', NULL))
		return -EINVAL;
	if (halal_add_ipv4(*(__be32 *)ip_bytes))
		return -ENOMEM;
	return count;
}

static const struct file_operations halal_blocked_ips_fops = {
	.write = halal_blocked_ips_write,
	.llseek = default_llseek,
};

static int __init halal_securityfs_init(void)
{
	halal_secfs_dir = securityfs_create_dir("halal_lsm", NULL);
	if (IS_ERR_OR_NULL(halal_secfs_dir)) {
		halal_secfs_dir = NULL;
		return 0;
	}

	halal_secfs_stats = securityfs_create_file("stats", 0444, halal_secfs_dir, NULL, &halal_stats_fops);
	halal_secfs_khushu = securityfs_create_file("khushu_mode", 0600, halal_secfs_dir, NULL, &halal_khushu_fops);
	halal_secfs_ips = securityfs_create_file("blocked_ips", 0600, halal_secfs_dir, NULL, &halal_blocked_ips_fops);
	return 0;
}

#ifdef MODULE

static unsigned int halal_nf_hook_v4(void *priv, struct sk_buff *skb,
				     const struct nf_hook_state *state)
{
	struct iphdr *iph;

	if (!skb)
		return NF_ACCEPT;
	iph = ip_hdr(skb);
	if (iph && halal_is_v4_blocked(iph->daddr)) {
		atomic64_inc(&halal_blocked_v4_count);
		pr_warn_ratelimited("Dropped IPv4 telemetry packet: %pI4\n", &iph->daddr);
		return NF_DROP;
	}
	return NF_ACCEPT;
}

static unsigned int halal_nf_hook_v6(void *priv, struct sk_buff *skb,
				     const struct nf_hook_state *state)
{
	struct ipv6hdr *ip6h;

	if (!skb)
		return NF_ACCEPT;
	ip6h = ipv6_hdr(skb);
	if (ip6h && halal_is_v6_blocked(&ip6h->daddr)) {
		atomic64_inc(&halal_blocked_v6_count);
		pr_warn_ratelimited("Dropped IPv6 telemetry packet: %pI6c\n", &ip6h->daddr);
		return NF_DROP;
	}
	return NF_ACCEPT;
}

static struct nf_hook_ops halal_nf_ops[] = {
	{
		.hook = halal_nf_hook_v4,
		.pf = NFPROTO_IPV4,
		.hooknum = NF_INET_LOCAL_OUT,
		.priority = NF_IP_PRI_FILTER,
	},
	{
		.hook = halal_nf_hook_v6,
		.pf = NFPROTO_IPV6,
		.hooknum = NF_INET_LOCAL_OUT,
		.priority = NF_IP6_PRI_FILTER,
	},
};

static int __init halal_mod_init(void)
{
	int ret;

	/* Seed default placeholder telemetry IP (10.0.0.10) */
	halal_add_ipv4(cpu_to_be32(0x0A00000A));
	ret = nf_register_net_hooks(&init_net, halal_nf_ops, ARRAY_SIZE(halal_nf_ops));
	if (ret)
		return ret;
	halal_securityfs_init();
	pr_info("Halal OS Telemetry Shield module loaded (Netfilter + RCU + securityfs).\n");
	return 0;
}

static void __exit halal_mod_exit(void)
{
	struct halal_blocked_v4 *v4, *tmp4;
	struct halal_blocked_v6 *v6, *tmp6;

	nf_unregister_net_hooks(&init_net, halal_nf_ops, ARRAY_SIZE(halal_nf_ops));
	if (!IS_ERR_OR_NULL(halal_secfs_ips)) {
		securityfs_remove(halal_secfs_ips);
		halal_secfs_ips = NULL;
	}
	if (!IS_ERR_OR_NULL(halal_secfs_khushu)) {
		securityfs_remove(halal_secfs_khushu);
		halal_secfs_khushu = NULL;
	}
	if (!IS_ERR_OR_NULL(halal_secfs_stats)) {
		securityfs_remove(halal_secfs_stats);
		halal_secfs_stats = NULL;
	}
	if (!IS_ERR_OR_NULL(halal_secfs_dir)) {
		securityfs_remove(halal_secfs_dir);
		halal_secfs_dir = NULL;
	}
	mutex_lock(&halal_list_lock);
	list_for_each_entry_safe(v4, tmp4, &halal_v4_list, list) {
		list_del_rcu(&v4->list);
		kfree_rcu(v4, rcu);
	}
	list_for_each_entry_safe(v6, tmp6, &halal_v6_list, list) {
		list_del_rcu(&v6->list);
		kfree_rcu(v6, rcu);
	}
	mutex_unlock(&halal_list_lock);
	synchronize_rcu();
	pr_info("Halal OS Telemetry Shield module unloaded.\n");
}

module_init(halal_mod_init);
module_exit(halal_mod_exit);

MODULE_LICENSE("GPL");
MODULE_AUTHOR("Halal OS Core Team");
MODULE_DESCRIPTION("Halal OS Telemetry & Privacy Shield (Netfilter/RCU/securityfs)");

#else /* Built-in LSM mode (CONFIG_SECURITY_HALAL=y) */

static int halal_socket_connect(struct socket *sock, struct sockaddr *address, int addrlen)
{
	if (!address)
		return 0;

	if (address->sa_family == AF_INET && addrlen >= sizeof(struct sockaddr_in)) {
		struct sockaddr_in *addr4 = (struct sockaddr_in *)address;
		if (halal_is_v4_blocked(addr4->sin_addr.s_addr)) {
			atomic64_inc(&halal_blocked_v4_count);
			pr_warn_ratelimited("Blocked IPv4 telemetry endpoint: %pI4\n",
					    &addr4->sin_addr.s_addr);
			return -EACCES;
		}
	} else if (address->sa_family == AF_INET6 && addrlen >= sizeof(struct sockaddr_in6)) {
		struct sockaddr_in6 *addr6 = (struct sockaddr_in6 *)address;
		if (halal_is_v6_blocked(&addr6->sin6_addr)) {
			atomic64_inc(&halal_blocked_v6_count);
			pr_warn_ratelimited("Blocked IPv6 telemetry endpoint: %pI6c\n",
					    &addr6->sin6_addr);
			return -EACCES;
		}
	}

	return 0;
}

static struct security_hook_list halal_hooks[] __ro_after_init = {
	LSM_HOOK_INIT(socket_connect, halal_socket_connect),
};

fs_initcall(halal_securityfs_init);

#if LINUX_VERSION_CODE >= KERNEL_VERSION(6, 8, 0)
static const struct lsm_id halal_lsmid = {
	.name = "halal_lsm",
	.id = LSM_ID_UNDEF,
};
#endif

static int __init halal_lsm_init(void)
{
	halal_add_ipv4(cpu_to_be32(0x0A00000A));
#if LINUX_VERSION_CODE >= KERNEL_VERSION(6, 8, 0)
	security_add_hooks(halal_hooks, ARRAY_SIZE(halal_hooks), &halal_lsmid);
#else
	security_add_hooks(halal_hooks, ARRAY_SIZE(halal_hooks), "halal_lsm");
#endif
	pr_info("Halal OS LSM initialized (RCU IPv4/IPv6 blocklist + securityfs).\n");
	return 0;
}

DEFINE_LSM(halal_lsm) = {
	.name = "halal_lsm",
	.init = halal_lsm_init,
};

#endif /* MODULE */
