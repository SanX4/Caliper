// Signs the list of a release with the key of the Android app, for the updates of
// the Windows app: src-tauri/src/signature.rs. Run by android-release.ps1:
//   java SignList.java <key file> <list>
// The password is in CALIPER_KEY_PASSWORD, and nowhere else.
import java.io.File;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.KeyStore;
import java.security.PrivateKey;
import java.security.Signature;

class SignList {
    public static void main(String[] args) throws Exception {
        char[] password = System.getenv("CALIPER_KEY_PASSWORD").toCharArray();
        KeyStore keys = KeyStore.getInstance(new File(args[0]), password);
        Signature signature = Signature.getInstance("SHA256withRSA");
        signature.initSign((PrivateKey) keys.getKey("caliper", password));
        signature.update(Files.readAllBytes(Path.of(args[1])));
        Files.write(Path.of(args[1] + ".sig"), signature.sign());
    }
}
