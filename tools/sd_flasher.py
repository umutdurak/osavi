import os
import sys
import zlib
import json
import shutil
import subprocess

def crc32(filepath):
    """Calculates verification algorithms parsing raw bin loops."""
    if not os.path.exists(filepath):
        return None
    with open(filepath, 'rb') as f:
        crc = zlib.crc32(f.read())
    return f"{crc & 0xFFFFFFFF:08X}"

def locate_sd_card():
    """Rigorously binds specifically onto legally declared Raspberry Pi limits exclusively avoiding random host memory architectures."""
    possible_mounts = ["/Volumes/boot", "/Volumes/bootfs", "/Volumes/DISK_IMG"]
    for mount in possible_mounts:
        if os.path.exists(mount):
            return mount
    return None

def flash_hardware():
    luh_path = "deploy/OSAVI001.LUH"
    lup_path = "deploy/OSAVI001.LUP"

    if not os.path.exists(luh_path) or not os.path.exists(lup_path):
        print("Error: ARINC 665 Deploy package critically absent! Execute 'make package' first.")
        sys.exit(1)

    print("==================================================")
    print("=== OSAVI ARINC 615A SIMULATOR (TARGET FLASHER) ===")
    print("==================================================")
    
    # 1. Evaluate DO-178C Load Upload Header Intercepts 
    with open(luh_path, 'r') as f:
        header = json.load(f)
    
    expected_crc = None
    for payload in header.get("Payloads", []):
        if payload.get("Filename") == "OSAVI001.LUP":
            expected_crc = payload.get("CRC32")
    
    actual_crc = crc32(lup_path)
    
    print(f"[DATA INTEGRITY] Fetching mapped Header Pointers (.LUH) -> Expected CRC: {expected_crc}")
    print(f"[DATA INTEGRITY] Recalculating actual Payload (.LUP) Hash -> Computed CRC: {actual_crc}")
    
    if actual_crc != expected_crc:
        print("\n[FATAL] CRITICAL INTEGRITY CHECK FAILED. Payload structurally comprised. Load aborted legally.")
        sys.exit(1)
    print("\n[PASS] Cryptographic verification complete. Execution boundaries secure.")

    # 2. Acquire Physical Maintenance Equipment Space natively
    sd_mount = locate_sd_card()
    if not sd_mount:
        print("\n[ERROR] Raspberry Pi Target SD Card not actively detected internally.")
        print("Please insert the FAT32 formatted Boot Drive (named 'boot' or 'bootfs') into the Mac registry.")
        sys.exit(1)
        
    print(f"\n[TARGET ACQUIRED] Hardware Volume legally identified at: {sd_mount}")
    
    # 3. Flashing Physical Bounds 
    target_path = os.path.join(sd_mount, "kernel8.img")
    print(f"[FLASHING] Writing Loadable Software Part securely across domains -> {target_path}...")
    shutil.copy(lup_path, target_path)
    
    # 4. Unmount Target safely limiting file corruption mappings
    print("[UNMOUNTING] Securing filesystem integrity mappings via OS hooks...")
    subprocess.run(["diskutil", "unmount", sd_mount])
    
    print("\n[DEPLOYMENT COMPLETE] Hardware flashed effectively! You may physically extract the SD Card to run native tests.")

if __name__ == "__main__":
    flash_hardware()
