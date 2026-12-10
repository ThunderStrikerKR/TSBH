// Developer-side MOIS ADSClient adapter. Never bundled with the desktop app.
// Source contract: https://update.juso.go.kr/api_down.html
// Compile against the current official ADSClient SDK. Do not execute against
// an unreviewed SDK or assume the example's data-type code is the approved one.
import kr.go.ads.client.*;
import java.nio.file.*;
import java.nio.charset.StandardCharsets;
import java.time.LocalDate;
import java.time.format.DateTimeFormatter;
import java.util.ArrayList;
import java.util.List;

public final class CollectJusoDaily {
    private static String required(String name) {
        String value = System.getenv(name);
        if (value == null || value.trim().isEmpty()) throw new IllegalStateException("Required collector configuration is missing");
        return value.trim();
    }
    private static LocalDate day(String value) {
        if (!value.matches("[0-9]{8}")) throw new IllegalArgumentException("Invalid official file date");
        return LocalDate.parse(value, DateTimeFormatter.BASIC_ISO_DATE);
    }
    private static void collect(String[] args) throws Exception {
        if (args.length != 3) throw new IllegalArgumentException("Usage: CollectJusoDaily OUTPUT FROM_YYYYMMDD TO_YYYYMMDD");
        LocalDate from = day(args[1]), to = day(args[2]);
        if (from.isAfter(to)) throw new IllegalArgumentException("Invalid collection interval");
        String key = required("JUSO_UPDATE_APP_KEY");
        String code = required("JUSO_UPDATE_CNTC_CD");
        if (!code.matches("[0-9]{6}")) throw new IllegalArgumentException("Invalid approved data code");
        Path root = Paths.get(args[0]).toAbsolutePath().normalize();
        Files.createDirectory(root); // fresh, unique staging directory
        ADSReceiver ads = new ADSReceiver();
        ads.setFilePath(root.toString());
        ads.setCreateDateDirectory(ADSUtils.YYYYMMDD);
        // Different generations of the same file date must not silently collide.
        ads.setUsingDate(ADSUtils.MAKE_DATE);
        ReceiveDatas result = ads.receiveAddr(key, "D", code, "Y", args[1], args[2]);
        if (result == null || result.getResult() != 0 || !"P0000".equals(result.getResCode()))
            throw new IllegalStateException("Official address collection was not accepted");
        List<String> receipt = new ArrayList<>();
        receipt.add("file_date\tmake_date\tretry\tdata_code\trelative_file");
        for (Object entry : result.getReceiveDatas(ADSUtils.UPDATE_ASC)) {
            ReceiveData data = (ReceiveData) entry;
            if (!"P0000".equals(data.getResCode()) || !code.equals(data.getCntcCode()))
                throw new IllegalStateException("An official file is unavailable or outside the approved product");
            String fileDay = data.getFileDate(), makeDay = data.getCreateDate(), retry = data.getRetryYn();
            day(fileDay); day(makeDay);
            if (!"Y".equals(retry) && !"N".equals(retry))
                throw new IllegalStateException("Unknown correction status");
            Path file = Paths.get(data.getFilePath()).toRealPath();
            if (!file.startsWith(root.toRealPath()) || !Files.isRegularFile(file))
                throw new IllegalStateException("Official file path is outside staging");
            String relative = root.toRealPath().relativize(file).toString().replace('\\', '/');
            if (relative.indexOf('\t') >= 0 || relative.indexOf('\n') >= 0 || relative.indexOf('\r') >= 0)
                throw new IllegalStateException("Invalid receipt filename");
            receipt.add(String.join("\t", fileDay, makeDay, retry, code, relative));
        }
        // The receipt is created only after the entire official response succeeds.
        // A missing date or a correction is NOT converted into an empty daily file.
        Files.write(root.resolve("receipt.tsv"), receipt, StandardCharsets.UTF_8, StandardOpenOption.CREATE_NEW);
        System.out.println("Official response received: " + (receipt.size() - 1) + " file(s)");
    }
    public static void main(String[] args) {
        try { collect(args); }
        catch (Exception error) {
            // Never print SDK exceptions or response bodies, which could contain the key.
            System.err.println("Official address collection did not complete; no successful receipt published.");
            System.exit(1);
        }
    }
}
