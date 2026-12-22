from __future__ import annotations

import ipaddress
import re
import socket

HOST_NAME = re.compile(r"[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?")
HOME_NETWORKS = [ipaddress.ip_network(block) for block in ("192.168.0.0/16", "10.0.0.0/8", "172.16.0.0/12")]


def outgoing_address() -> list[str]:
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as probe:
        try:
            probe.connect(("192.0.2.1", 9))
            return [probe.getsockname()[0]]
        except OSError:
            return []


def resolved_addresses(name: str) -> list[str]:
    try:
        found = socket.getaddrinfo(name, None, socket.AF_INET, socket.SOCK_STREAM)
    except OSError:
        return []
    return [entry[4][0] for entry in found]


def home_addresses(addresses: list[str]) -> list[str]:
    ranked = []
    for address in dict.fromkeys(addresses):
        parsed = ipaddress.ip_address(address)
        rank = next((place for place, block in enumerate(HOME_NETWORKS) if parsed in block), None)
        if rank is not None:
            ranked.append((rank, address))
    return [address for _, address in sorted(ranked, key=lambda entry: entry[0])]


def shareable_hosts(computer_name: str, in_container: bool) -> list[str]:
    if not in_container:
        return home_addresses(outgoing_address())
    if not HOST_NAME.fullmatch(computer_name):
        return []
    own = set(outgoing_address())
    found = [address for address in resolved_addresses(computer_name) if address not in own]
    return [*home_addresses(found), f"{computer_name.lower()}.local"]
