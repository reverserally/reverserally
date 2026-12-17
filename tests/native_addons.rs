use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "rr-addons-{}",
            reverserally_game::profiles::new_id()
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn assets() -> PathBuf {
    Path::new(env!("GAME_ROOT")).join("assets")
}

#[test]
fn preview_batch_renders_both_generations_and_preserves_settings_and_files() {
    let dir = Scratch::new();
    let path = dir.0.join("manifest.json");
    let game = || {
        Command::new(env!("CARGO_BIN_EXE_reverserally-game"))
            .arg("--previews")
            .arg(&path)
            .arg("--data-dir")
            .arg(dir.0.join("player"))
            .arg("--palette")
            .arg(assets().join("palettes/RR/ReverseRally.pal"))
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .output()
            .unwrap()
    };
    let pack = assets().join("cars/RR/ReverseRally.car");
    let mut batch = json!({"schema":1,"items":[
        {"kind":"car","path":pack,"index":1,"model":"sd","size":128,"output":"sd.png"},
        {"kind":"car","path":pack,"index":1,"model":"hd","size":128,"output":"hd.png"},
        {"kind":"car","path":pack,"index":1,"model":"sd","primary_color":[255,0,0],"secondary_color":[0,255,255],"size":128,"output":"paint.png"},
        {"kind":"track","path":assets().join("../fixtures/oval.trk"),"size":128,"output":"gr1.png"},
        {"kind":"track","path":assets().join("tracks/RR/Aragon.track"),"view":"map","size":128,"output":"gr2.png"}
    ]});
    let mut compiler = boon::Compiler::new();
    let mut schemas = boon::Schemas::new();
    let id = "file:///rr-schemas/previews.v1.json";
    compiler
        .add_resource(
            id,
            serde_json::from_str(include_str!("../schemas/previews.v1.json")).unwrap(),
        )
        .unwrap();
    let schema = compiler.compile(id, &mut schemas).unwrap();
    schemas.validate(&batch, schema).unwrap();
    let mut camera = batch.clone();
    camera["items"][3]["view"] = json!("camera");
    schemas.validate(&camera, schema).unwrap();
    camera["items"][0]["view"] = json!("camera");
    assert!(schemas.validate(&camera, schema).is_err());
    fs::write(&path, batch.to_string()).unwrap();
    let output = game();
    assert!(output.status.success(), "{output:?}");
    assert!(!dir.0.join("player").exists());
    let read = |name| fs::read(dir.0.join(name)).unwrap();
    for file in ["hd.png", "sd.png", "paint.png", "gr1.png", "gr2.png"] {
        let png = image::load_from_memory_with_format(&read(file), image::ImageFormat::Png)
            .unwrap()
            .to_rgba8();
        assert_eq!(png.dimensions(), (128, 128));
        assert!(png.pixels().any(|p| p != png.get_pixel(0, 0)));
    }
    let sd = read("sd.png");
    assert_ne!(sd, read("hd.png"));
    assert_ne!(sd, read("paint.png"));
    assert_ne!(read("gr1.png"), read("gr2.png"));
    batch["items"][1]["output"] = json!("../escape.png");
    batch["items"][2]["size"] = json!(513);
    batch["items"][3]["output"] = json!("fresh.png");
    batch["items"][4]["path"] = json!("missing.track");
    assert!(schemas.validate(&batch, schema).is_err());
    fs::write(&path, batch.to_string()).unwrap();
    let output = game();
    assert_eq!(output.status.code(), Some(1));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    for i in [0, 1, 2, 4] {
        assert!(report["items"][i]["error"].is_string());
    }
    assert_eq!(read("fresh.png"), read("gr1.png"));
    assert_eq!(read("sd.png"), sd);
    batch["items"][0]["unexpected"] = json!(true);
    for invalid in [
        camera,
        batch,
        json!({"schema":2,"items":[]}),
        json!({"schema":1,"items":vec![json!({"kind":"track","path":"a","output":"out.png","size":128});129]}),
    ] {
        fs::write(&path, invalid.to_string()).unwrap();
        let output = game();
        assert!(!output.status.success() && output.stdout.is_empty());
    }
}

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    process::{Child, ChildStdout, Stdio},
    time::{Duration, Instant},
};

struct Bridge {
    child: Child,
    // The server can still be printing startup messages after the first link.
    stdout: BufReader<ChildStdout>,
}

impl Bridge {
    fn lines(&mut self) -> impl Iterator<Item = String> + '_ {
        self.stdout.by_ref().lines().map(|line| line.unwrap())
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn request(
    address: &str,
    method: &str,
    path: &str,
    headers: &str,
    body: &str,
    expected: u16,
) -> Vec<u8> {
    request_with_etag(address, method, path, headers, body, expected).1
}

fn request_with_etag(
    address: &str,
    method: &str,
    path: &str,
    headers: &str,
    body: &str,
    expected: u16,
) -> (Option<String>, Vec<u8>) {
    let mut socket = TcpStream::connect(address).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(30)))
        .unwrap();
    let message = format!(
        "{method} {path} HTTP/1.1\r\n{headers}Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    socket.write_all(message.as_bytes()).unwrap();
    let mut response = Vec::new();
    socket.read_to_end(&mut response).unwrap();
    let split = response.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let headers = std::str::from_utf8(&response[..split]).unwrap();
    assert!(
        headers.starts_with(&format!("HTTP/1.1 {expected} ")),
        "{method} {path}: {headers}"
    );
    assert!(
        !headers
            .to_lowercase()
            .contains("access-control-allow-origin")
    );
    let tag = headers
        .lines()
        .find_map(|s| s.strip_prefix("ETag: "))
        .map(str::to_owned);
    (tag, response.split_off(split + 4))
}

fn start_bridge(data: &Path) -> Bridge {
    start_bridge_with(data, None, None)
}

fn start_bridge_with(data: &Path, addon: Option<&Path>, env_addon: Option<&Path>) -> Bridge {
    for file in [
        "cars/RR/ReverseRally.car",
        "tracks/RR/Aragon.track",
        "palettes/RR/ReverseRally.pal",
    ] {
        let dest = data.join("assets").join(file);
        fs::create_dir_all(dest.parent().unwrap()).unwrap();
        fs::copy(assets().join(file), dest).unwrap();
    }
    reverserally_game::profiles::initialize(&data.join("settings/profiles")).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_reverserally-server"));
    command
        .env_remove("REVERSERALLY_ADDON_DIR")
        .current_dir(data);
    if let Some(env_addon) = env_addon {
        command.env("REVERSERALLY_ADDON_DIR", env_addon);
    }
    if let Some(addon) = addon {
        command.arg("--addon-dir").arg(addon);
    }
    let mut child = command
        .args([
            "--no-browser",
            "--port",
            "0",
            "--game",
            env!("CARGO_BIN_EXE_reverserally-game"),
        ])
        .arg("--data-dir")
        .arg(data)
        .env("REVERSERALLY_EXTERNAL_ASSETS", data.join("assets"))
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let stdout = BufReader::new(child.stdout.take().unwrap());
    Bridge { child, stdout }
}

#[test]
fn local_bridge_picker_requires_its_own_link_and_refreshes_installed_addons() {
    let dir = Scratch::new();
    let data = &dir.0;
    let mut server = start_bridge(data);
    let picker = server
        .lines()
        .find(|line| line.contains("/#") && !line.contains("/addons/"))
        .unwrap();
    let (address, key) = picker
        .strip_prefix("http://")
        .unwrap()
        .split_once("/#")
        .unwrap();
    let host = format!("Host: {address}\r\n");
    let auth = format!("{host}Authorization: Bearer {key}\r\n");
    let path = "/launcher.json";
    let page = String::from_utf8(request(address, "GET", "/", &host, "", 200)).unwrap();
    let wordmark = r#"<header class="wordmark">ReverseRally</header>"#;
    let stylesheet = r#"href="/add-ons.css""#;
    assert!(page.contains(wordmark) && page.contains(stylesheet));
    let styles = include_str!("../src/bin/reverserally-server/add-ons.css");
    assert_eq!(
        request(address, "GET", "/add-ons.css", &host, "", 200),
        styles.as_bytes()
    );
    assert_eq!(
        request(address, "GET", "/fonts/FiraMono-Medium.ttf", &host, "", 200),
        include_bytes!("../resources/fonts/FiraMono-Medium.ttf")
    );
    assert!(page.contains(r#"href="/add-ons.html#develop-an-add-on""#));
    let guide = request(address, "GET", "/add-ons.html", &host, "", 200);
    assert_eq!(
        guide,
        include_bytes!(concat!(env!("OUT_DIR"), "/add-ons.html"))
    );
    let guide = String::from_utf8(guide).unwrap();
    assert!(guide.contains(wordmark) && guide.contains(styles));
    assert!(guide.contains(r#"id="develop-an-add-on""#));
    assert!(guide.contains("--addon-dir ./my-career"));
    assert!(guide.contains("GET previews/&lt;id&gt;.png"));
    assert!(guide.contains("GET storage/&lt;slot&gt;/backups/&lt;n&gt;"));
    assert!(guide.contains("If-None-Match"));
    assert!(guide.contains("result_events_v1"));
    assert!(guide.contains("&lt;script"));
    assert!(!guide.contains("<script"));
    assert!(!guide.contains(key));
    assert!(!guide.contains(&data.display().to_string()));
    for link in guide.split("<a href=\"").skip(1) {
        let href = link.split_once('"').unwrap().0;
        let id = href
            .strip_prefix('#')
            .expect("Guide links must work offline");
        assert!(guide.contains(&format!(r#"id="{id}""#)), "Missing {href}");
    }
    assert!(!page.contains(key));
    assert!(!page.contains(&data.display().to_string()));
    request(address, "GET", path, &host, "", 401);
    request(
        address,
        "GET",
        path,
        &format!("{auth}Origin: https://external.invalid\r\n"),
        "",
        403,
    );
    request(address, "GET", "/api/v1/catalog", &auth, "", 401);
    let picker =
        || serde_json::from_slice::<Value>(&request(address, "GET", path, &auth, "", 200)).unwrap();
    let root = data.join("addons");
    let initial = picker();
    assert_eq!(initial["folder"], json!(root));
    assert_eq!(initial["addons"], json!({}));
    assert!(initial["development"].is_null());
    let sample = &initial["sample"];
    let sample_url = format!("/addons/{}/", sample["id"].as_str().unwrap());
    let sample_auth = auth.replace(key, sample["token"].as_str().unwrap());
    let example = include_str!("../resources/quick-race/index.html");
    assert!(example.contains(wordmark) && example.contains(stylesheet));
    assert_eq!(
        request(address, "GET", &sample_url, &host, "", 200),
        example.as_bytes()
    );
    request(
        address,
        "GET",
        &format!("{sample_url}../index.html"),
        &host,
        "",
        404,
    );
    request(address, "GET", path, &sample_auth, "", 401);
    request(address, "GET", "/api/v1/catalog", &sample_auth, "", 200);
    for name in ["Garage-1", "bad name", "unfinished"] {
        fs::create_dir(root.join(name)).unwrap();
        if name != "unfinished" {
            fs::write(root.join(name).join("index.html"), name).unwrap();
        }
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(root.join("Garage-1"), root.join("linked")).unwrap();
    let installed = picker();
    assert_eq!(installed["sample"], *sample);
    let token = installed["addons"]["Garage-1"].as_str().unwrap();
    assert_eq!(installed["addons"], json!({"Garage-1": token}));
    assert_eq!(picker(), installed);
    let addon = auth.replace(key, token);
    request(address, "GET", path, &addon, "", 401);
    request(address, "GET", "/api/v1/catalog", &addon, "", 200);
    assert_eq!(
        request(address, "GET", "/addons/Garage-1/", &host, "", 200),
        b"Garage-1"
    );
    fs::remove_file(root.join("Garage-1/index.html")).unwrap();
    assert_eq!(picker()["addons"], json!({}));
    request(address, "GET", "/api/v1/catalog", &addon, "", 401);
}

#[test]
fn local_bridge_development_folder_is_live_and_separate_from_installed_and_example() {
    let dir = Scratch::new();
    let data = &dir.0;
    let installed = data.join("addons/Garage");
    let project = Path::new("working copy/Garage");
    let dev = data.join(project);
    fs::create_dir_all(&installed).unwrap();
    fs::create_dir_all(dev.join("scripts")).unwrap();
    fs::write(installed.join("index.html"), "installed").unwrap();
    fs::write(dev.join("index.html"), "development").unwrap();
    fs::write(dev.join(".secret.json"), "{}").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&installed, dev.join("linked")).unwrap();

    // A relative flag overrides even an invalid environment value. Starting
    // again with the same absolute folder should reopen its private save.
    for (flag, env) in [(Some(project), Path::new("missing")), (None, dev.as_path())] {
        let mut server = start_bridge_with(data, flag, Some(env));
        let launch = server
            .lines()
            .find(|line| line.contains("/#") && !line.contains("/addons/"))
            .unwrap();
        let (address, key) = launch
            .strip_prefix("http://")
            .unwrap()
            .split_once("/#")
            .unwrap();
        let host = format!("Host: {address}\r\n");
        let auth = |token: &str| format!("{host}Authorization: Bearer {token}\r\n");
        let picker = || {
            serde_json::from_slice::<Value>(&request(
                address,
                "GET",
                "/launcher.json",
                &auth(key),
                "",
                200,
            ))
            .unwrap()
        };
        let entries = picker();
        assert_eq!(entries["development"]["name"], "Garage");
        let id = entries["development"]["id"].as_str().unwrap();
        let base = format!("/addons/{id}/");
        let get = |file: &str, status| {
            request(address, "GET", &format!("{base}{file}"), &host, "", status)
        };
        assert_eq!(get("", 200), b"development");
        assert_eq!(
            request(address, "GET", "/addons/Garage/", &host, "", 200),
            b"installed"
        );
        for text in ["first", "changed"] {
            fs::write(dev.join("scripts/main.js"), text).unwrap();
            assert_eq!(get("scripts/main.js", 200), text.as_bytes());
        }
        for file in [
            "../index.html",
            "%2e%2e/index.html",
            ".secret.json",
            "linked/index.html",
        ] {
            get(file, 404);
        }
        assert_eq!(picker(), entries);
        let token = entries["development"]["token"].as_str().unwrap();
        request(address, "GET", "/launcher.json", &auth(token), "", 401);
        let store = "/api/v1/storage/main";
        if flag.is_some() {
            let origin = format!(
                "{}Origin: http://{address}\r\nIf-None-Match: *\r\n",
                auth(token)
            );
            request(address, "PUT", store, &origin, r#"{"test":1}"#, 200);
        }
        assert_eq!(
            request(address, "GET", store, &auth(token), "", 200),
            br#"{"test":1}"#
        );
        for other in [&entries["sample"]["token"], &entries["addons"]["Garage"]] {
            request(
                address,
                "GET",
                store,
                &auth(other.as_str().unwrap()),
                "",
                404,
            );
        }
    }
}

#[test]
fn local_bridge_rejects_invalid_development_roots_before_opening_a_browser() {
    let dir = Scratch::new();
    let reject = |folder: &Path| {
        let result = Command::new(env!("CARGO_BIN_EXE_reverserally-server"))
            .arg("--no-browser")
            .arg("--addon-dir")
            .arg(folder)
            .arg("--game")
            .arg(dir.0.join("missing-game"))
            .output()
            .unwrap();
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("index.html"));
    };
    reject(&dir.0);
    #[cfg(unix)]
    {
        let real = dir.0.join("real");
        fs::create_dir(&real).unwrap();
        fs::write(real.join("index.html"), "index").unwrap();
        let link = dir.0.join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        reject(&link);
        reject(&link.join(""));
        std::os::unix::fs::symlink(real.join("index.html"), dir.0.join("index.html")).unwrap();
        reject(&dir.0);
    }
}

#[test]
fn local_bridge_serves_only_installed_assets_and_validated_requests() {
    let dir = Scratch::new();
    let data = &dir.0;
    for addon in ["career", "league"] {
        let path = data.join("addons").join(addon);
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join("index.html"), addon).unwrap();
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(data.join("settings"), data.join("addons/career/link")).unwrap();
    let mut server = start_bridge(data);
    let mut links = server.lines();
    let first = links.next().unwrap();
    let (address, token) = first
        .strip_prefix("http://")
        .unwrap()
        .split_once("/addons/career/#")
        .unwrap();
    assert!(address.starts_with("127.0.0.1:"));
    let second = links.next().unwrap();
    let other = second.split_once("/addons/league/#").unwrap().1;
    assert_ne!(token, other);
    let host = format!("Host: {address}\r\n");
    let auth = format!("{host}Authorization: Bearer {token}\r\n");
    let origin = format!("{auth}Origin: http://{address}\r\n");
    let get = |path: &str| request(address, "GET", path, &auth, "", 200);
    let query = |path: &str| serde_json::from_slice::<Value>(&get(path)).unwrap();
    let catalog = "/api/v1/catalog";
    request(address, "GET", catalog, &host, "", 401);
    request(
        address,
        "GET",
        catalog,
        &format!("{host}Authorization: Bearer wrong\r\n"),
        "",
        401,
    );
    request(
        address,
        "GET",
        catalog,
        "Host: external.invalid\r\n",
        "",
        403,
    );
    request(
        address,
        "GET",
        catalog,
        &format!("{auth}Origin: https://external.invalid\r\n"),
        "",
        403,
    );
    request(address, "GET", catalog, &format!("{auth}{host}"), "", 400);
    assert_eq!(
        request(address, "GET", "/addons/career/", &host, "", 200),
        b"career"
    );
    for path in [
        "/addons/career/../../settings/settings.json",
        "/addons/career/%2e%2e/settings.json",
        "/addons/career/link/settings.json",
        "/addons/career/.secret.json",
        "/api/v1/previews/bogus.png",
    ] {
        request(address, "GET", path, &auth, "", 404);
    }
    let listing = query(catalog);
    assert!(listing.get("data_dir").is_none());
    let car = &listing["cars"][0];
    let track = &listing["tracks"][0];
    for (entry, option) in [(car, ""), (track, "?view=map")] {
        assert!(entry.get("path").is_none());
        let url = format!("/api/v1/previews/{}.png", entry["id"].as_str().unwrap());
        request(address, "GET", &format!("{url}?view=bogus"), &auth, "", 400);
        let url = format!("{url}{option}");
        let png = get(&url);
        assert!(image::load_from_memory_with_format(&png, image::ImageFormat::Png).is_ok());
        assert_eq!(png, get(&url));
    }
    assert_eq!(
        fs::read_dir(data.join("cache/addon-bridge"))
            .unwrap()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|s| s == "png"))
            .count(),
        2
    );
    assert!(query("/api/v1/profiles")["profiles"][0]["profile_id"].is_string());
    let store = "/api/v1/storage/season";
    let create = format!("{origin}If-None-Match: *\r\n");
    request(address, "PUT", store, &create, r#"{"round":3}"#, 200);
    assert_eq!(query(store), json!({"round":3}));
    request(address, "GET", store, &auth.replace(token, other), "", 404);
    let other_slots = request(
        address,
        "GET",
        "/api/v1/storage",
        &auth.replace(token, other),
        "",
        200,
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&other_slots).unwrap()["slots"],
        json!([])
    );
    #[cfg(unix)]
    {
        let folder = data.join("addon-data/saves-league");
        fs::create_dir(&folder).unwrap();
        let linked = folder.join("slot-season.json");
        std::os::unix::fs::symlink(data.join("settings/settings.json"), &linked).unwrap();
        request(address, "GET", store, &auth.replace(token, other), "", 403);
        request(
            address,
            "PUT",
            store,
            &create.replace(token, other),
            "{}",
            403,
        );
        assert!(linked.is_symlink());
    }
    let results = "/api/v1/results";
    assert_eq!(query(results)["items"], json!([]));
    let db = data.join("rr.sqlite");
    assert!(!db.exists());
    let writer = rusqlite::Connection::open(&db).unwrap();
    writer
        .execute_batch(include_str!(
            "../crates/engine/src/lap_database/results.sql"
        ))
        .unwrap();
    writer.execute_batch(r#"INSERT INTO session_results VALUES('one','session','{"track":{"name":"Test"},"completed_unix_ms":1}');
        INSERT INTO result_events VALUES(1,'one','published',NULL,1);"#).unwrap();
    assert_eq!(query(results)["items"][0]["result_id"], "one");
    writer
        .execute_batch("INSERT INTO result_events VALUES(2,'one','invalidated','repeat',2)")
        .unwrap();
    assert_eq!(query(results)["items"], json!([]));
    assert_eq!(query("/api/v1/results/one")["is_current"], false);
    assert_eq!(
        query("/api/v1/events?after=1")["items"][0]["event"],
        "invalidated"
    );
    drop(writer);
    let race = "/api/v1/race";
    let valid = json!({"schema":1,"request_id":"round-1","track":track["id"],"laps":1,
        "roster":[{"profile_id":"guest","car":car["id"],"controller":"ai"}]});
    for headers in [
        &auth,
        &format!("{auth}Origin: null\r\n"),
        &format!("{auth}Origin: https://external.invalid\r\n"),
    ] {
        request(address, "POST", race, headers, &valid.to_string(), 403);
    }
    for change in [
        json!({"track":"../../unknown.trk"}),
        json!({"track":car["id"]}),
        json!({"schema":2}),
        json!({"laps":0}),
        json!({"flags":["--editor"]}),
        json!({"roster":[{"profile_id":"a","car":"external.car"}]}),
        json!({"roster":[{"profile_id":"a","car":car["id"],"car_index":1}]}),
    ] {
        let mut bad = valid.clone();
        bad.as_object_mut()
            .unwrap()
            .extend(change.as_object().unwrap().clone());
        request(address, "POST", race, &origin, &bad.to_string(), 400);
    }
    request(address, "GET", race, &auth, "", 404);
    // A selected file disappearing before launch makes the real game reject
    // the request before opening a window. No stale result can be reported.
    fs::remove_file(data.join("assets/tracks/RR/Aragon.track")).unwrap();
    request(address, "POST", race, &origin, &valid.to_string(), 202);
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let status = query(race);
        assert_eq!(status["request_id"], "round-1");
        if status["status"] != "running" {
            assert_eq!(status["status"], "failed");
            assert!(status["result"].is_null());
            break;
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn preview_reads_the_saved_palette_without_migrating_or_falling_back() {
    let dir = Scratch::new();
    let settings = dir.0.join("settings/settings.json");
    fs::create_dir(settings.parent().unwrap()).unwrap();
    let mut config = reverserally_game::settings::defaults().unwrap();
    config.graphics.palette = Some("selected.pal".into());
    let original = serde_json::to_vec(&config).unwrap();
    fs::write(&settings, &original).unwrap();
    let manifest = dir.0.join("previews.json");
    let item = json!({"kind":"track","path":assets().join("../fixtures/oval.trk"),"size":64,"output":"preview.png"});
    fs::write(&manifest, json!({"schema":1,"items":[item]}).to_string()).unwrap();
    let export = || {
        Command::new(env!("CARGO_BIN_EXE_reverserally-game"))
            .arg("--previews")
            .arg(&manifest)
            .arg("--data-dir")
            .arg(&dir.0)
            .output()
            .unwrap()
    };
    assert!(!export().status.success());
    assert!(!dir.0.join("preview.png").exists());
    fs::copy(
        assets().join("palettes/RR/ReverseRally.pal"),
        settings.with_file_name("selected.pal"),
    )
    .unwrap();
    let output = export();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(fs::read(&settings).unwrap(), original);
    assert!(!dir.0.join("settings/profiles").exists());
}

#[test]
#[ignore = "requires an offscreen graphics adapter"]
fn camera_previews_share_a_renderer_without_reusing_the_previous_scene() {
    let dir = Scratch::new();
    let path = dir.0.join("manifest.json");
    let gr1 = assets().join("../fixtures/oval.trk");
    let gr2 = assets().join("tracks/RR/Aragon.track");
    let batch = json!({"schema":1,"items":[
        {"kind":"track","path":gr1,"view":"camera","size":256,"output":"surkit.png"},
        {"kind":"track","path":gr2,"view":"camera","size":256,"output":"aragon.png"},
        {"kind":"track","path":gr2,"view":"map","size":256,"output":"map.png"},
        {"kind":"track","path":gr1,"view":"camera","size":128,"output":"small.png"}
    ]});
    fs::write(&path, batch.to_string()).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_reverserally-game"))
        .arg("--previews")
        .arg(&path)
        .arg("--data-dir")
        .arg(dir.0.join("player"))
        .arg("--palette")
        .arg(assets().join("palettes/RR/ReverseRally.pal"))
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    let report: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(report["items"].as_array().unwrap().len(), 4);
    assert!(!dir.0.join("player").exists());
    let read = |file: &str, dimensions| {
        let png = image::open(dir.0.join(file)).unwrap().to_rgba8();
        assert_eq!(png.dimensions(), dimensions);
        let distinct = png
            .pixels()
            .map(|p| p.0)
            .collect::<std::collections::HashSet<_>>();
        assert!(distinct.len() > 100, "blank or incomplete {file}");
        png
    };
    let camera = |file, dimensions| {
        let png = read(file, dimensions);
        assert_eq!(
            png.get_pixel(0, 0)[3],
            0,
            "transparent background in {file}"
        );
        assert_eq!(
            png.get_pixel(png.width() / 2, png.height() / 2)[3],
            255,
            "opaque terrain in {file}"
        );
        assert!(
            png.pixels().any(|p| (1..255).contains(&p[3])),
            "antialiased edges in {file}"
        );
        png
    };
    let surkit = camera("surkit.png", (256, 144));
    let aragon = camera("aragon.png", (256, 144));
    assert_ne!(aragon, surkit);
    assert!(read("map.png", (256, 256)).pixels().all(|p| p[3] == 255));
    camera("small.png", (128, 72));
}

fn storage_bridge(data: &Path) -> (Bridge, String, String) {
    let dir = data.join("addons/garage");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("index.html"), "garage").unwrap();
    let mut server = start_bridge(data);
    let link = server.lines().next().unwrap();
    let (address, token) = link
        .strip_prefix("http://")
        .unwrap()
        .split_once("/addons/garage/#")
        .unwrap();
    let headers =
        format!("Host: {address}\r\nAuthorization: Bearer {token}\r\nOrigin: http://{address}\r\n");
    (server, address.to_owned(), headers)
}

#[test]
fn local_bridge_saves_require_current_versions_and_recover_after_restart() {
    let dir = Scratch::new();
    let list = "/api/v1/storage";
    let slot = "/api/v1/storage/season-1";
    let other = "/api/v1/storage/other";
    let (server, addr, headers) = storage_bridge(&dir.0);
    let create = format!("{headers}If-None-Match: *\r\n");
    let update = |tag: &str| format!("{headers}If-Match: {tag}\r\n");
    let round = |n| format!(r#"{{"round":{n}}}"#);
    request(&addr, "PUT", list, &create, "{}", 404);
    request(&addr, "GET", slot, &headers, "", 404);
    request(&addr, "PUT", slot, &headers, "{}", 428);
    request(&addr, "PUT", slot, &create, "[]", 400);
    request(&addr, "PUT", slot, &create, "{", 400);
    let mut tag = request_with_etag(&addr, "PUT", slot, &create, &round(1), 200)
        .0
        .unwrap();
    let (old, first) = request_with_etag(&addr, "GET", slot, &headers, "", 200);
    assert_eq!(first, round(1).as_bytes());
    assert_eq!(old.as_ref(), Some(&tag));
    request(&addr, "PUT", slot, &headers, "{}", 428);
    request(&addr, "PUT", slot, &update("*"), "{}", 412);
    request(&addr, "PUT", slot, &update(&tag), "[]", 400);
    request(&addr, "PUT", slot, &create, "{}", 412);
    request(&addr, "PUT", other, &create, "{}", 200);
    for n in 2..=5 {
        let next = request_with_etag(&addr, "PUT", slot, &update(&tag), &round(n), 200)
            .0
            .unwrap();
        assert_ne!(tag, next);
        tag = next;
    }
    // A retry with identical bytes or a stale tab must not rotate backups.
    request(&addr, "PUT", slot, &update(&tag), &round(5), 200);
    request(&addr, "PUT", slot, &update(&old.unwrap()), "{}", 412);
    request(&addr, "DELETE", slot, &headers, "", 428);
    request(&addr, "DELETE", slot, &update("\"stale\""), "", 412);
    request(
        &addr,
        "DELETE",
        slot,
        &update(&tag).replace(&format!("Origin: http://{addr}\r\n"), ""),
        "",
        403,
    );
    drop(server);

    let (_server, addr, headers) = storage_bridge(&dir.0);
    let get = |path: &str| request(&addr, "GET", path, &headers, "", 200);
    let slots = || serde_json::from_slice::<Value>(&get(list)).unwrap()["slots"].clone();
    assert_eq!(slots(), json!(["other", "season-1"]));
    assert_eq!(get(slot), round(5).as_bytes());
    for i in 1..=3 {
        assert_eq!(get(&format!("{slot}/backups/{i}")), round(5 - i).as_bytes());
    }
    request(
        &addr,
        "GET",
        &format!("{slot}/backups/4"),
        &headers,
        "",
        404,
    );
    let backup = format!("{slot}/backups/1");
    let restore = format!("{headers}If-Match: {tag}\r\n");
    let recovered = String::from_utf8(get(&backup)).unwrap();
    let tag = request_with_etag(&addr, "PUT", slot, &restore, &recovered, 200)
        .0
        .unwrap();
    assert_eq!(get(slot), round(4).as_bytes());
    assert_eq!(get(&backup), round(5).as_bytes());
    let delete = format!("{headers}If-Match: {tag}\r\n");
    request(&addr, "DELETE", &backup, &delete, "", 404);
    request(&addr, "DELETE", slot, &delete, "", 200);
    assert_eq!(slots(), json!(["other"]));
    assert_eq!(get(other), b"{}");
    request(&addr, "GET", slot, &headers, "", 404);
    request(&addr, "PUT", slot, &delete, "{}", 412);
    for i in 1..=3 {
        request(
            &addr,
            "GET",
            &format!("{slot}/backups/{i}"),
            &headers,
            "",
            404,
        );
    }
}

#[test]
fn local_bridge_bounds_storage_paths_sizes_and_slot_count() {
    let dir = Scratch::new();
    let (_server, addr, headers) = storage_bridge(&dir.0);
    let create = format!("{headers}If-None-Match: *\r\n");
    let put = |name: &str, body: &str, status| {
        request(
            &addr,
            "PUT",
            &format!("/api/v1/storage/{name}"),
            &create,
            body,
            status,
        )
    };
    for name in [
        "",
        "a/",
        "..",
        "../x",
        "a.b",
        "a\\b",
        "A",
        "%2e",
        "x/backups/1",
        &"a".repeat(65),
    ] {
        put(name, "{}", 404);
    }
    let slot = "/api/v1/storage/large";
    let large = format!(r#"{{"x":"{}"}}"#, "x".repeat(4 * 1024 * 1024 - 8));
    put("large", &large, 200);
    assert_eq!(
        request(&addr, "GET", slot, &headers, "", 200),
        large.as_bytes()
    );
    // Send only headers for requests the bridge rejects before reading a body.
    for (method, path, limit) in [
        ("PUT", slot, 4 * 1024 * 1024),
        ("POST", "/api/v1/race", 256 * 1024),
    ] {
        let mut socket = TcpStream::connect(&addr).unwrap();
        write!(socket, "{method} {path} HTTP/1.1\r\n{create}Content-Type: application/json\r\nContent-Length: {}\r\n\r\n", limit + 1).unwrap();
        socket.shutdown(std::net::Shutdown::Write).unwrap();
        let mut response = String::new();
        socket.read_to_string(&mut response).unwrap();
        assert!(response.starts_with("HTTP/1.1 413 "));
    }
    for i in 1..32 {
        put(&format!("save-{i}"), "{}", 200);
    }
    put("overflow", "{}", 409);
}

#[cfg(unix)]
#[test]
fn local_bridge_refuses_linked_save_directories_and_backups_without_rotation() {
    use std::os::unix::fs::symlink;
    let dir = Scratch::new();
    let (_server, addr, headers) = storage_bridge(&dir.0);
    let slot = "/api/v1/storage/test";
    let root = dir.0.join("addon-data");
    let folder = root.join("saves-garage");
    let create = format!("{headers}If-None-Match: *\r\n");
    for link in [&root, &folder] {
        symlink(&dir.0, link).unwrap();
        request(&addr, "GET", "/api/v1/storage", &headers, "", 403);
        request(&addr, "PUT", slot, &create, "{}", 403);
        fs::remove_file(link).unwrap();
        fs::create_dir(link).unwrap();
    }
    let tag = request_with_etag(&addr, "PUT", slot, &create, "{}", 200)
        .0
        .unwrap();
    let update = format!("{headers}If-Match: {tag}\r\n");
    let backup = folder.join("slot-test.bak3.json");
    symlink(folder.join("slot-test.json"), &backup).unwrap();
    request(
        &addr,
        "GET",
        &format!("{slot}/backups/3"),
        &headers,
        "",
        403,
    );
    request(&addr, "PUT", slot, &update, r#"{"x":1}"#, 403);
    request(&addr, "DELETE", slot, &update, "", 403);
    assert_eq!(request(&addr, "GET", slot, &headers, "", 200), b"{}");
    assert!(backup.is_symlink());
    assert!(!folder.join("slot-test.bak1.json").exists());
}
