import groovy.json.JsonSlurper

plugins {
    id("com.android.application")
    id("com.google.devtools.ksp")
}

val root = rootDir.parentFile
val product = JsonSlurper().parse(root.resolve("src-tauri/tauri.conf.json")) as Map<*, *>
// Another one for a trial of updates: -PtrialVersion=9.0.0
val version = findProperty("trialVersion") as String? ?: product["version"] as String
val number = version.split(".").map(String::toInt)
val oldest = 29

android {
    namespace = "app.caliper"
    compileSdk { version = release(37) { minorApiLevel = 2 } }
    buildToolsVersion = "37.0.0"
    ndkVersion = "30.0.16248370"

    defaultConfig {
        applicationId = "app.caliper.android"
        minSdk = oldest
        targetSdk = 36
        versionName = version
        versionCode = number[0] * 10000 + number[1] * 100 + number[2]
        resValue("string", "app_name", product["productName"] as String)
        buildConfigField("boolean", "TRIAL", "false")
        // Nothing: where the core says.
        buildConfigField("String", "RELEASES", "\"\"")
        ndk { abiFilters += "arm64-v8a" }
    }
    buildFeatures {
        buildConfig = true
        resValues = true
    }
    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
        }
        // As the release, but beside it on the phone, with data of its own, and
        // open to the checks.
        create("trial") {
            initWith(getByName("release"))
            applicationIdSuffix = ".trial"
            resValue("string", "app_name", "${product["productName"]} trial")
            buildConfigField("boolean", "TRIAL", "true")
            buildConfigField("String", "RELEASES", "\"http://127.0.0.1:47399\"")
            signingConfig = signingConfigs.getByName("debug")
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    packaging { resources.excludes += "META-INF/**" }
}

dependencies {
    implementation("androidx.activity:activity:1.13.1")
    implementation("androidx.webkit:webkit:1.18.0")
    implementation("androidx.appfunctions:appfunctions:1.0.0")
    ksp("androidx.appfunctions:appfunctions-compiler:1.0.0")
}

/** The core, built by Cargo with the compiler of the NDK. */
abstract class BuildCore @Inject constructor(private val exec: ExecOperations) : DefaultTask() {
    @get:Internal abstract val workspace: DirectoryProperty
    @get:Internal abstract val compiler: DirectoryProperty
    @get:Input abstract val api: Property<Int>
    @get:OutputDirectory abstract val libraries: DirectoryProperty

    @TaskAction
    fun build() {
        val bin = compiler.get().asFile
        val exe = if (System.getProperty("os.name").startsWith("Windows")) ".exe" else ""
        val clang = bin.resolve("clang$exe").path
        val target = "--target=aarch64-linux-android${api.get()}"
        val triple = "aarch64-linux-android"
        exec.exec {
            workingDir(workspace)
            commandLine("cargo", "build", "--release", "--locked", "-p", "caliper-mobile", "--target", triple)
            environment("CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER", clang)
            // Messages about errors name source files. Where those are on this
            // computer is nobody's business. The last one that fits counts.
            val short = listOf(
                workspace.get().asFile.path to "src",
                "${System.getenv("CARGO_HOME") ?: "${System.getProperty("user.home")}/.cargo"}${File.separator}registry${File.separator}src" to "crates",
            ).map { (from, to) -> "--remap-path-prefix=$from=$to" }
            environment("CARGO_ENCODED_RUSTFLAGS", (short + "-Clink-arg=$target").joinToString("\u001f"))
            environment("CC_aarch64_linux_android", clang)
            environment("CFLAGS_aarch64_linux_android", target)
            environment("AR_aarch64_linux_android", bin.resolve("llvm-ar$exe").path)
        }
        val built = workspace.get().asFile.resolve("target/$triple/release/libcaliper_mobile.so")
        built.copyTo(libraries.get().asFile.resolve("arm64-v8a/${built.name}"), overwrite = true)
    }
}

/** The screens, the same as in the Windows app. */
abstract class BuildScreens @Inject constructor(private val exec: ExecOperations) : DefaultTask() {
    @get:Internal abstract val source: DirectoryProperty
    @get:InputFiles abstract val licences: ConfigurableFileCollection
    @get:OutputDirectory abstract val assets: DirectoryProperty

    @TaskAction
    fun build() {
        val out = assets.get().asFile.resolve("ui")
        exec.exec {
            workingDir(source)
            commandLine("node", "node_modules/vite/bin/vite.js", "build", "--outDir", out.path, "--emptyOutDir", "--mode", "phone")
        }
        // They have to come with every copy, and an app is one file.
        licences.forEach { it.copyTo(assets.get().asFile.resolve("licences/${it.name}"), overwrite = true) }
    }
}

/** Words that Android itself shows, such as the names of the tiles. It follows
    the language of the phone, and the rest that of the app. */
abstract class BuildWords : DefaultTask() {
    @get:InputDirectory abstract val source: DirectoryProperty
    @get:Input abstract val called: Property<String>
    @get:OutputDirectory abstract val res: DirectoryProperty

    @TaskAction
    fun build() {
        val keys = listOf("today", "add.label", "task.start", "widget.about")
        for ((language, folder) in listOf("en" to "values", "fa" to "values-fa")) {
            val all = JsonSlurper().parse(source.get().asFile.resolve("$language.json")) as Map<*, *>
            val lines = keys.map { key ->
                val text = (all[key] as String).replace("{app}", called.get())
                val safe = text.replace("&", "&amp;").replace("<", "&lt;").replace("'", "\\'").replace("\"", "\\\"")
                "    <string name=\"${key.replace('.', '_')}\">$safe</string>"
            }
            val out = res.get().asFile.resolve("$folder/words.xml")
            out.parentFile.mkdirs()
            out.writeText("<resources>\n${lines.joinToString("\n")}\n</resources>\n")
        }
    }
}

androidComponents {
    val system = if (System.getProperty("os.name").startsWith("Windows")) "windows" else "linux"
    val core = tasks.register<BuildCore>("buildCore") {
        workspace.set(root)
        compiler.set(sdkComponents.ndkDirectory.map { it.dir("toolchains/llvm/prebuilt/$system-x86_64/bin") })
        api.set(oldest)
        // Cargo itself knows best what has changed.
        outputs.upToDateWhen { false }
    }
    val screens = tasks.register<BuildScreens>("buildScreens") {
        source.set(root.resolve("ui"))
        licences.from(root.resolve("LICENSE"), root.resolve("THIRD-PARTY-LICENSES.txt"))
        outputs.upToDateWhen { false }
    }
    val words = tasks.register<BuildWords>("buildWords") {
        source.set(root.resolve("ui/src/i18n"))
        called.set(product["productName"] as String)
    }
    onVariants {
        it.sources.res?.addGeneratedSourceDirectory(words, BuildWords::res)
        it.sources.jniLibs?.addGeneratedSourceDirectory(core, BuildCore::libraries)
        it.sources.assets?.addGeneratedSourceDirectory(screens, BuildScreens::assets)
    }
}
