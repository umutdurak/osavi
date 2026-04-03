import os
import sys
import zlib
import json
import shutil

def crc32(filepath):
    """Dynamically calculates the structural CRC32 bounds bridging the target file."""
    if not os.path.exists(filepath):
        return None
    with open(filepath, 'rb') as f:
        crc = zlib.crc32(f.read())
    return f"{crc & 0xFFFFFFFF:08X}"

def package_load():
    kernel_path = "kernel8.img"
    xml_path = "system_config.xml"
    deploy_dir = "deploy"

    # Pre-execution structural verification constraints 
    for p in [kernel_path, xml_path]:
        if not os.path.exists(p):
            print(f"Error: Payload constraint {p} missing! Execute standard compilation first.")
            sys.exit(1)

    os.makedirs(deploy_dir, exist_ok=True)

    # 1. Evaluate Loadable Software Part (LUP) Configuration 
    lup_crc = crc32(kernel_path)
    lup_size = os.path.getsize(kernel_path)
    lup_name = "OSAVI001.LUP"

    # 2. Evaluate Support Payload (LUS) Configuration
    lus_crc = crc32(xml_path)
    lus_size = os.path.getsize(xml_path)
    lus_name = "OSAVI001.LUS"

    # Transfer payloads to the safe deployment mapping bounds
    shutil.copy(kernel_path, os.path.join(deploy_dir, lup_name))
    shutil.copy(xml_path, os.path.join(deploy_dir, lus_name))

    # 3. Construct the generic educational Load Upload Header (LUH)
    luh_name = "OSAVI001.LUH"
    header_data = {
        "ARINC_665_Format": "Educational_JSON_Implementation",
        "Part_Number": "OSAVI-AERO-01",
        "Target_Hardware_ID": "RPI-ZERO-2W",
        "Total_Size_Bytes": lup_size + lus_size,
        "Payloads": [
            {
                "Filename": lup_name,
                "Type": "Data File (Binary Executable Kernel)",
                "Size_Bytes": lup_size,
                "CRC32": lup_crc
            },
            {
                "Filename": lus_name,
                "Type": "Support File (ARINC 653 XML Schema)",
                "Size_Bytes": lus_size,
                "CRC32": lus_crc
            }
        ]
    }

    # Bind the LUH Array formally into physical space
    header_path = os.path.join(deploy_dir, luh_name)
    with open(header_path, 'w') as f:
        json.dump(header_data, f, indent=4)

    print(f"[ARINC 665 PACKAGER] Successfully constructed Loadable Software Part (LSP) to {deploy_dir}/")
    print(f"   -> {luh_name} (Header generated bounding CRC limits)")
    print(f"   -> {lup_name} (Payload successfully evaluated: {lup_crc})")
    print(f"   -> {lus_name} (Blueprint cleanly bounded: {lus_crc})")

if __name__ == "__main__":
    package_load()
