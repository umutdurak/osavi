import xml.etree.ElementTree as ET
import sys
import os

def generate_config():
    if not os.path.exists("system_config.xml"):
        print("Error: system_config.xml not found.")
        sys.exit(1)

    tree = ET.parse("system_config.xml")
    root = tree.getroot()

    partitions = []

    schedule = root.find("PartitionSchedule")
    if schedule is not None:
        for partition in root.findall(".//Partition"):
            p_name = partition.get("Name", "Unknown")
            p_id = partition.get("Id", "0")
            entry = partition.get("EntryPoint", "")
            window = partition.get("WindowDurationMs", "10")
            core = partition.get("Core", "0")
            partitions.append((p_id, p_name, entry, window, core))

    header = """// AUTO-GENERATED from system_config.xml
// Do not edit manually.

use crate::sched;

#[cfg(not(feature = "conformity_tests"))]
pub fn load_xml_partitions() {
"""

    # Count sampling ports
    max_port_id = 1
    connections = root.find("ConnectionTable")
    if connections is not None:
        for port in connections.findall("SamplingPort"):
            p_id = int(port.get("Id", "0"))
            if p_id > max_port_id:
                max_port_id = p_id

    with open("src/config_gen.rs", "w") as f:
        f.write(header)
        for p in partitions:
            f.write(f"    // {p[1]} on Core {p[4]}, {p[3]}ms window\n")
            f.write(f"    sched::add_partition({p[4]}, {p[0]}, crate::{p[2]}, {p[3]});\n")
        f.write("}\n\n")
        f.write(f"pub const MAX_SAMPLING_PORTS: usize = {max_port_id + 1};\n")

    print(f"[XML Compiler] Generated src/config_gen.rs: {len(partitions)} partitions, {max_port_id + 1} sampling ports.")

if __name__ == "__main__":
    generate_config()
