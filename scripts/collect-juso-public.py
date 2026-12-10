"""Collect the public Korean road-address product and reuse release packaging.

No ADSClient, key, cookies or desktop changes. Dates in the public listing are
effective dates; daily TXT names carry the following day's generation date.
See ADDR-01F in docs/rust-migration/verification-ledger.json for live evidence.
"""
import argparse
import calendar
import datetime as dt
import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess
import tempfile
import urllib.parse
import urllib.request
import zipfile

BASE = "https://business.juso.go.kr"
REPO = "ThunderStrikerKR/TSBH"
TAG = "address-data-v1"
spec = importlib.util.spec_from_file_location("prepare_juso", Path(__file__).with_name("prepare-juso-release.py"))
prepare = importlib.util.module_from_spec(spec)
spec.loader.exec_module(prepare)


def listing(year, month):
    body = json.dumps(dict(rtlDtaDtlSn="1", year=str(year), month=f"{month:02d}", expand="Y")).encode()
    request = urllib.request.Request(BASE + "/api/jst/selectAttrbDBDwldList", data=body,
                                     headers={"Content-Type": "application/json"})
    with urllib.request.urlopen(request, timeout=60) as response:
        raw = response.read(2_000_001)
    if len(raw) > 2_000_000:
        raise ValueError("Official listing exceeds limit")
    result = json.loads(raw)
    if result.get("status") != 200:
        raise ValueError("Official listing failed")
    result = result["results"]
    products = {(r["RTL_DTA_CRT_CRTR_ENG_NM"], r["APLY_DTA_SE_CD"]) for r in result["possibleDataList"]}
    if not {("ALLRNADR_KOR", "11"), ("JUSUKRDAY", "22")} <= products:
        raise ValueError("Official product contract changed")
    return result


def download(row, daily, folder):
    effective = row["crtrYmd" if daily else "crtrYm"]
    params = dict(regYmd=effective[:4], reqType="JUSUKRDAY" if daily else "ALLRNADR_KOR",
                  stdde=effective, fileName=row["fileNm"], realFileName=row["tmprFileNm"],
                  intFileNo=row.get("fileSn") or "0", intNum=row.get("atflNo") or "0")
    if not daily:
        if row["ctpvClsfCd"] != "00" or row["fileTypeNm"] != "ALLRNADR_KOR":
            raise ValueError("Expected national Korean full product")
        params["ctprvnCd"] = "00"
    target = folder / (effective + "-source.zip")
    limit = prepare.MAX_DAILY if daily else prepare.MAX_FULL
    digest = hashlib.sha256()
    size = 0
    url = BASE + "/api/jst/download?" + urllib.parse.urlencode(params)
    with urllib.request.urlopen(url, timeout=300) as response, target.open("xb") as out:
        for block in iter(lambda: response.read(1024 * 1024), b""):
            size += len(block)
            if size > limit:
                raise ValueError("Official archive exceeds limit")
            digest.update(block)
            out.write(block)
    if not size or not zipfile.is_zipfile(target):
        raise ValueError("Official response is not a ZIP")
    return target, {"effective": effective, "request": params, "sha256": digest.hexdigest(), "size": size}


def normalize_daily(source, row, folder):
    effective = row["crtrYmd"]
    generated = (prepare.day(effective) + dt.timedelta(days=1)).strftime("%Y%m%d")
    expected = {f"AlterD.JUSUKR.{generated}.TH_SGCO_RNADR_{side}.TXT": width
                for side, width in (("MST", 24), ("LNBR", 14))}
    target = folder / (effective + "-client.zip")
    count = 0
    receipt = []
    with zipfile.ZipFile(source) as archive, zipfile.ZipFile(target, "x", compression=zipfile.ZIP_DEFLATED) as out:
        entries = archive.infolist()
        if len(entries) != 2 or {i.filename for i in entries} != set(expected):
            raise ValueError("Daily archive generation date or pair changed")
        for entry in sorted(entries, key=lambda i: i.filename):
            if entry.file_size > 128 * 1024 * 1024:
                raise ValueError("Daily TXT exceeds limit")
            data = archive.read(entry)  # CRC checked before normalization
            no_data = data.strip(b"\r\n") == b"No Data"
            if no_data:
                data = b""
            for line in data.decode("cp949").splitlines():
                fields = line.split("|")
                width = expected[entry.filename]
                if len(fields) == width + 1 and fields[-1] == "":
                    fields.pop()
                if len(fields) != width:
                    raise ValueError("Unexpected official daily field count")
                count += 1
            name = entry.filename.replace(generated, effective)
            # Stable ZIP metadata makes identical upstream inputs idempotent.
            info = zipfile.ZipInfo(name, (1980, 1, 1, 0, 0, 0))
            info.compress_type = zipfile.ZIP_DEFLATED
            out.writestr(info, data)
            receipt.append({"source": entry.filename, "target": name, "noData": no_data})
    if count != int(row["dtaVl"]):
        raise ValueError("Daily row count differs from official listing")
    return target, receipt


def gh(*args, capture=False):
    return subprocess.run(["gh", *args, "--repo", REPO], check=True,
                          stdout=subprocess.PIPE if capture else None, text=True).stdout


def publish(folder):
    manifest = json.loads((folder / "manifest.json").read_text(encoding="utf-8"))
    # Query the collection to distinguish an absent release from an access error.
    releases = json.loads(gh("release", "list", "--limit", "100", "--json", "tagName,isDraft", capture=True))
    release = next((r for r in releases if r["tagName"] == TAG), None)
    exists = release is not None
    if exists and not release["isDraft"]:
        with tempfile.TemporaryDirectory() as tmp:
            gh("release", "download", TAG, "--pattern", "manifest.json", "--dir", tmp)
            old = json.loads((Path(tmp) / "manifest.json").read_text(encoding="utf-8"))
        latest = lambda m: (m["daily"] or [m["full"]])[-1]["date"]
        if manifest["full"]["date"] < old["full"]["date"] or latest(manifest) < latest(old):
            raise ValueError("Refusing to publish an older address chain")
        if old == manifest:
            print("Public address chain unchanged; no upload.")
            return
    elif not exists:
        gh("release", "create", TAG, "--draft", "--target", "main", "--title", "Official Korean address data",
           "--notes", "Public MOIS Korean road-address data. Immutable SHA-256 named ZIPs; manifest published last. See source-receipt.json for provenance.")
    assets = json.loads(gh("release", "view", TAG, "--json", "assets", capture=True))["assets"]
    names = {a["name"]: a["size"] for a in assets}
    for asset in [manifest["full"], *manifest["daily"]]:
        if asset["name"] in names:
            if names[asset["name"]] != asset["size"]:
                raise ValueError("Existing immutable asset size differs")
        else:
            gh("release", "upload", TAG, str(folder / asset["name"]))
    gh("release", "upload", TAG, str(folder / "source-receipt.json"), "--clobber")
    gh("release", "upload", TAG, str(folder / "manifest.json"), "--clobber")
    if not exists or release["isDraft"]:
        gh("release", "edit", TAG, "--draft=false", "--latest=false")
    print("Published address chain; manifest uploaded last.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, required=True, help="new release staging directory")
    parser.add_argument("--publish", action="store_true", help="publish to the existing desktop release URL")
    args = parser.parse_args()
    if args.out.exists():
        raise ValueError("Use a new staging directory")
    today = (dt.datetime.now(dt.timezone.utc) + dt.timedelta(hours=9)).date()
    current = listing(today.year, today.month)
    available = [r for r in current["allMonthFileList"] if r["isExist"] == "Y"]
    if not available:  # January before the first current-year full snapshot
        available = [r for r in listing(today.year - 1, 12)["allMonthFileList"] if r["isExist"] == "Y"]
    full_row = max(available, key=lambda r: r["crtrYm"])
    ym = full_row["crtrYm"]
    year, month = int(ym[:4]), int(ym[4:])
    cutoff = dt.date(year, month, calendar.monthrange(year, month)[1])
    if cutoff >= today or (today - cutoff).days > 400:
        raise ValueError("Full snapshot is outside the supported client interval")
    days = {}
    cursor = cutoff + dt.timedelta(days=1)
    while cursor <= today:
        result = current if (cursor.year, cursor.month) == (today.year, today.month) else listing(cursor.year, cursor.month)
        for row in result["dayFileList"]:
            if row["isExist"] == "Y" and cutoff < prepare.day(row["crtrYmd"]) < today:
                previous = days.setdefault(row["crtrYmd"], row)
                if previous != row:
                    raise ValueError("Conflicting official daily listings")
        cursor = (cursor.replace(day=28) + dt.timedelta(days=4)).replace(day=1)
    if max(days, default=cutoff.strftime("%Y%m%d")) != (today - dt.timedelta(days=1)).strftime("%Y%m%d"):
        raise ValueError("Yesterday's official data not available; keep previous release")
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=args.out.parent) as tmp:
        root = Path(tmp)
        stage = root / "release"
        stage.mkdir()
        full_path, full_receipt = download(full_row, False, root)
        full = prepare.package(full_path, cutoff.strftime("%Y%m%d"), "full", stage)
        daily, receipts = [], []
        cursor = cutoff + dt.timedelta(days=1)
        while cursor < today:
            date = cursor.strftime("%Y%m%d")
            if date not in days:
                raise ValueError("Missing official daily date; keep previous release")
            row = days[date]
            source, receipt = download(row, True, root)
            normalized, receipt["entries"] = normalize_daily(source, row, root)
            daily.append(prepare.package(normalized, date, "daily", stage))
            receipts.append(receipt)
            cursor += dt.timedelta(days=1)
        manifest = dict(schemaVersion=1, source="MOIS-JUSO-RNADDRKOR", full=full, daily=daily)
        receipt = dict(source=BASE + "/jst/jstAddressDownload?menu=1", full=full_receipt, daily=receipts)
        for name, value in (("manifest.json", manifest), ("source-receipt.json", receipt)):
            (stage / name).write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        stage.rename(args.out)
    print(f"Prepared national full {cutoff:%Y%m%d} and {len(daily)} consecutive daily ZIPs.")
    if args.publish:
        publish(args.out)


if __name__ == "__main__":
    main()
