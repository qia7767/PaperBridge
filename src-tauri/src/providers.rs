use reqwest::blocking::Client;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
static CREDENTIAL_CHANGE: std::sync::Mutex<()> = std::sync::Mutex::new(());
static LOCAL_CLIENT: std::sync::OnceLock<Client> = std::sync::OnceLock::new();
pub const ENGINES: &[&str] = &[
    "hymt",
    "hymt3",
    "argos",
    "google",
    "mymemory",
    "lingva",
    "libretranslate",
    "deepl",
    "openai",
    "openai-compatible",
    "gemini",
    "anthropic",
];
pub fn client(local: bool) -> Result<Client, String> {
    if local {
        if let Some(client) = LOCAL_CLIENT.get() {
            return Ok(client.clone());
        }
    }
    let b = Client::builder()
        .connect_timeout(std::time::Duration::from_secs(12))
        .timeout(std::time::Duration::from_secs(if local { 300 } else { 90 }))
        .user_agent("PaperBridge/0.1");
    let b = if local { b.no_proxy() } else { b };
    let client = b.build().map_err(|_| "无法初始化网络连接".to_owned())?;
    if local {
        let _ = LOCAL_CLIENT.set(client);
        return Ok(LOCAL_CLIENT.get().unwrap().clone());
    }
    Ok(client)
}
pub fn response(r: reqwest::blocking::RequestBuilder) -> Result<Value, String> {
    use std::io::Read;
    let response = r.send().map_err(|e| {
        if e.is_timeout() {
            "服务连接或响应超时，请稍后重试".to_owned()
        } else if e.is_connect() {
            "无法连接服务，请检查网络、代理和服务地址".to_owned()
        } else {
            "网络请求失败，请检查服务配置".to_owned()
        }
    })?;
    let code = response.status();
    if !code.is_success() {
        let reason = match code.as_u16() {
            400 | 422 => "请求参数或模型不受支持",
            401 => "API 密钥无效或未提供",
            403 => "服务拒绝访问，请检查权限或地区限制",
            404 => "接口地址或模型不存在",
            408 | 504 => "服务响应超时",
            413 => "请求内容过长",
            429 => "服务限流或额度不足，请稍后重试",
            456 => "翻译额度已用尽",
            500..=599 => "服务暂时不可用，请稍后重试",
            _ => "服务请求未成功",
        };
        return Err(format!("HTTP {}：{reason}", code.as_u16()));
    }
    let mut body = Vec::new();
    response
        .take(8 * 1024 * 1024 + 1)
        .read_to_end(&mut body)
        .map_err(|_| "无法读取服务响应")?;
    if body.len() > 8 * 1024 * 1024 {
        return Err("服务响应过大".into());
    }
    let v: Value = serde_json::from_slice(&body).map_err(|_| "服务返回了无效的 JSON 数据")?;
    if v.get("error").is_some_and(|e| !e.is_null()) {
        return Err("服务返回错误响应，请检查接口、模型或服务状态".into());
    }
    Ok(v)
}
fn default_url(id: &str) -> &str {
    match id {
        "openai" => "https://api.openai.com/v1",
        "gemini" => "https://generativelanguage.googleapis.com/v1beta",
        "anthropic" => "https://api.anthropic.com/v1",
        "deepl" => "https://api-free.deepl.com/v2",
        "libretranslate" => "https://translate.disroot.org",
        "lingva" => "https://lingva.vercel.app",
        _ => "",
    }
}
pub fn clean_profile(id: &str, p: &Value) -> Result<Value, String> {
    if ![
        "openai",
        "openai-compatible",
        "gemini",
        "anthropic",
        "deepl",
        "libretranslate",
        "lingva",
    ]
    .contains(&id)
    {
        return Err("不支持的接口".into());
    }
    let url = p["url"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(default_url(id))
        .trim()
        .trim_end_matches('/');
    let u = reqwest::Url::parse(url).map_err(|_| "API 地址无效")?;
    if !u.username().is_empty()
        || u.password().is_some()
        || u.query().is_some()
        || u.fragment().is_some()
    {
        return Err("地址不能包含账户、密钥或查询参数".into());
    }
    let local = matches!(
        u.host_str(),
        Some("127.0.0.1" | "localhost" | "[::1]" | "::1")
    );
    if u.scheme() != "https" && !(local && u.scheme() == "http") {
        return Err("请使用 HTTPS 地址；本机地址可使用 HTTP".into());
    }
    if ["openai", "gemini", "anthropic"].contains(&id) && url != default_url(id) {
        return Err("该服务请使用官方地址；其他地址请选择自定义 API".into());
    }
    if id == "deepl"
        && !matches!(
            url,
            "https://api-free.deepl.com/v2" | "https://api.deepl.com/v2"
        )
    {
        return Err("DeepL 地址无效".into());
    }
    let vision = p["vision"].as_bool().unwrap_or(false);
    let direct = p["direct"].as_bool().unwrap_or(false);
    if direct && !vision {
        return Err("直接翻译图片前请允许图片输入".into());
    }
    Ok(
        json!({"url":url,"model":p["model"].as_str().unwrap_or("").trim(),"vision":vision,"direct":direct}),
    )
}
fn account(id: &str, url: &str) -> String {
    format!(
        "{}:{:x}",
        id,
        Sha256::digest(url.trim_end_matches('/').as_bytes())
    )
}
pub fn key(id: &str, url: &str) -> String {
    let account = account(id, url);
    if blocked_keys().get(&account).and_then(Value::as_bool) == Some(true) {
        return String::new();
    }
    if let Some((_, s)) = crate::system::credential_read(&format!("PaperBridge.API/{account}")) {
        return s;
    }
    for target in [
        "ClicknTranslate.API".to_owned(),
        format!("{account}@ClicknTranslate.API"),
    ] {
        if let Some((name, s)) = crate::system::credential_read(&target) {
            if name == account {
                return s;
            }
        }
    }
    String::new()
}
pub fn prepare(id: &str, p: &Value, secret: &str) -> Result<Value, String> {
    let _guard = CREDENTIAL_CHANGE.lock().map_err(|_| "凭据正在修改")?;
    let profile = clean_profile(id, p)?;
    if !secret.is_empty() {
        let a = account(id, profile["url"].as_str().unwrap());
        crate::system::credential_write(&format!("PaperBridge.API/{a}"), &a, secret)?;
        let mut blocked = blocked_keys();
        if let Some(o) = blocked.as_object_mut() {
            o.remove(&a);
        }
        crate::config::atomic(
            &crate::root()?.join("data/disabled-api-keys.json"),
            &blocked,
        )?;
    }
    Ok(
        json!({"ok":true,"has_key":!key(id,profile["url"].as_str().unwrap()).is_empty(),"profile":profile}),
    )
}
pub fn forget_key(id: &str, url: &str) -> Result<(), String> {
    let _guard = CREDENTIAL_CHANGE.lock().map_err(|_| "凭据正在修改")?;
    let a = account(id, url);
    let mut blocked = blocked_keys();
    blocked[&a] = json!(true);
    crate::config::atomic(
        &crate::root()?.join("data/disabled-api-keys.json"),
        &blocked,
    )?;
    match keyring::Entry::new("PaperBridge", &format!("PaperBridge.API/{a}"))
        .and_then(|e| e.delete_credential())
    {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(_) => Err("系统凭据删除失败；研译已停止使用该密钥".into()),
    }
}
fn blocked_keys() -> Value {
    crate::root()
        .ok()
        .and_then(|r| std::fs::read(r.join("data/disabled-api-keys.json")).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(json!({}))
}
pub fn language(code: &str) -> String {
    let names: Value = serde_json::from_str(include_str!("language_names.json")).unwrap();
    names[code].as_str().unwrap_or(code).to_owned()
}
pub fn language_exists(code: &str) -> bool {
    serde_json::from_str::<Value>(include_str!("language_names.json"))
        .is_ok_and(|v| v[code].is_string())
}
fn prompt(text: &str, target: &str) -> String {
    format!("Translate the following text into {}. Output only the translation, preserving references, formulas and paragraph breaks.\n\n{}",language(target),text)
}
fn content(v: &Value, protocol: &str) -> Result<String, String> {
    if v["choices"][0]["finish_reason"] == "length"
        || v["candidates"][0]["finishReason"] == "MAX_TOKENS"
        || v["stop_reason"] == "max_tokens"
        || v["status"] == "incomplete"
    {
        return Err("模型输出长度达到限制，请缩小选区或分段翻译".into());
    }
    if v["choices"][0]["message"]["refusal"]
        .as_str()
        .is_some_and(|s| !s.is_empty())
        || v["stop_reason"] == "refusal"
        || v["promptFeedback"]["blockReason"].is_string()
        || ["SAFETY", "RECITATION", "BLOCKLIST", "PROHIBITED_CONTENT"]
            .contains(&v["candidates"][0]["finishReason"].as_str().unwrap_or(""))
    {
        return Err("模型未生成译文，请调整输入或更换模型".into());
    }
    let s = match protocol {
        "chat" => v["choices"][0]["message"]["content"]
            .as_str()
            .map(str::to_owned),
        "gemini" => v["candidates"][0]["content"]["parts"].as_array().map(|a| {
            a.iter()
                .filter(|p| p["thought"].as_bool() != Some(true))
                .filter_map(|p| p["text"].as_str())
                .collect::<Vec<_>>()
                .join("")
        }),
        "anthropic" => v["content"].as_array().map(|a| {
            a.iter()
                .filter(|p| p["thought"].as_bool() != Some(true))
                .filter_map(|p| p["text"].as_str())
                .collect::<Vec<_>>()
                .join("")
        }),
        _ => v["output"].as_array().map(|a| {
            a.iter()
                .flat_map(|p| p["content"].as_array().into_iter().flatten())
                .filter(|p| p["thought"].as_bool() != Some(true))
                .filter_map(|p| p["text"].as_str())
                .collect::<Vec<_>>()
                .join("")
        }),
    };
    s.filter(|s| !s.trim().is_empty())
        .ok_or("模型没有返回有效文本".into())
}
fn api(
    id: &str,
    text: &str,
    target: &str,
    image: Option<&str>,
    c: &Value,
) -> Result<String, String> {
    api_with_terms(id, text, target, image, c, "")
}
fn api_with_terms(
    id: &str,
    text: &str,
    target: &str,
    image: Option<&str>,
    c: &Value,
    terminology: &str,
) -> Result<String, String> {
    let (provider, profile, secret) = crate::api_presets::resolve(id, c)?;
    let id = provider.as_str();
    let url = profile["url"].as_str().unwrap();
    let model = profile["model"].as_str().unwrap_or("");
    if model.is_empty() {
        return Err("请先在模型管理的 API 预设中填写模型名称".into());
    }
    if secret.is_empty()
        && !(id == "openai-compatible"
            && matches!(
                reqwest::Url::parse(url)
                    .ok()
                    .and_then(|u| u.host_str().map(str::to_owned))
                    .as_deref(),
                Some("127.0.0.1" | "localhost" | "::1")
            ))
    {
        return Err("请先配置 API 密钥".into());
    }
    if image.is_some() && !crate::api_presets::supports_ocr(id) {
        return Err("请先为该服务允许图片输入".into());
    }
    let input = if image.is_some() {
        text.to_owned()
    } else {
        prompt(text, target)
    };
    let input = format!("{terminology}{input}");
    let http = client(false)?;
    let (request, protocol) = build_api_request(&http, id, &input, model, url, &secret, image)?;
    content(&response(request)?, protocol)
}
fn build_api_request(
    http: &Client,
    id: &str,
    input: &str,
    model: &str,
    url: &str,
    secret: &str,
    image: Option<&str>,
) -> Result<(reqwest::blocking::RequestBuilder, &'static str), String> {
    let model = if id == "gemini" {
        model.trim().trim_start_matches("models/")
    } else {
        model.trim()
    };
    let (request, protocol) = match id {
        "gemini" => {
            let mut parts = vec![json!({"text":input})];
            if let Some(img) = image {
                parts.push(json!({"inline_data":{"mime_type":"image/png","data":img}}))
            }
            (
                http.post(format!("{url}/models/{model}:generateContent"))
                    .header("x-goog-api-key", secret)
                    .json(&json!({"contents":[{"parts":parts}],"generationConfig":{}})),
                "gemini",
            )
        }
        "anthropic" => {
            let mut parts = vec![json!({"type":"text","text":input})];
            if let Some(img) = image {
                parts.push(json!({"type":"image","source":{"type":"base64","media_type":"image/png","data":img}}))
            }
            (http.post(format!("{url}/messages")).header("x-api-key",secret).header("anthropic-version","2023-06-01").json(&json!({"model":model,"max_tokens":8192,"messages":[{"role":"user","content":parts}]})),"anthropic")
        }
        "openai" => {
            let mut parts = vec![json!({"type":"input_text","text":input})];
            if let Some(img) = image {
                parts.push(json!({"type":"input_image","image_url":format!("data:image/png;base64,{img}")}))
            }
            (
                http.post(format!("{url}/responses"))
                    .bearer_auth(secret)
                    .json(&json!({"model":model,"store":false,"input":[{"role":"user","content":parts}]})),
                "responses",
            )
        }
        _ => {
            let value = if let Some(img) = image {
                json!([{"type":"text","text":input},{"type":"image_url","image_url":{"url":format!("data:image/png;base64,{img}")}}])
            } else {
                json!(input)
            };
            (
                http.post(format!("{url}/chat/completions"))
                    .bearer_auth(secret)
                    .json(&json!({"model":model,"messages":[{"role":"user","content":value}]})),
                "chat",
            )
        }
    };
    Ok((request, protocol))
}
pub fn vision(
    id: &str,
    image: &str,
    source: &str,
    target: &str,
    direct: bool,
    c: &Value,
) -> Result<String, String> {
    let instruction = if direct {
        format!(
            "Translate all text in this image into {}. Output only the translated text.",
            language(target)
        )
    } else {
        format!("Extract all {} text in this image. Output only the original text in reading order, preserving paragraphs.",language(source))
    };
    api(id, &instruction, target, Some(image), c)
}
pub fn translate(
    text: &str,
    source: &str,
    target: &str,
    engine: &str,
    c: &Value,
) -> Result<String, String> {
    translate_with_terms(text, source, target, engine, c, "")
}
pub fn translate_with_terms(
    text: &str,
    source: &str,
    target: &str,
    engine: &str,
    c: &Value,
    terminology: &str,
) -> Result<String, String> {
    let id = crate::api_presets::find(engine, c)
        .and_then(|p| p["provider"].as_str())
        .unwrap_or(engine);
    if ["openai", "openai-compatible", "gemini", "anthropic"].contains(&id) {
        return api_with_terms(engine, text, target, None, c, terminology);
    }
    let (profile, secret) = if ["lingva", "libretranslate", "deepl"].contains(&id) {
        let (_, p, k) = crate::api_presets::resolve(engine, c)?;
        (p, k)
    } else {
        (json!({"url":""}), String::new())
    };
    if id == "deepl" && secret.is_empty() {
        return Err("请在 API 预设中配置 DeepL 密钥".into());
    }
    let http = client(false)?;
    let (request, protocol) = build_text_request(
        &http,
        id,
        text,
        source,
        target,
        profile["url"].as_str().unwrap_or(""),
        &secret,
    )?;
    parse_text_response(protocol, &response(request)?)
}
fn build_text_request(
    http: &Client,
    id: &str,
    text: &str,
    source: &str,
    target: &str,
    url: &str,
    secret: &str,
) -> Result<(reqwest::blocking::RequestBuilder, &'static str), String> {
    let source = provider_code(source, id, false);
    let target = provider_code(target, id, true);
    let timeout = std::time::Duration::from_secs(25);
    Ok(match id{
"google"=>(http.get("https://translate.googleapis.com/translate_a/single").timeout(timeout).query(&[("client","gtx"),("sl",source),("tl",target),("dt","t"),("q",text)]),"google"),
"mymemory"=>(http.get("https://api.mymemory.translated.net/get").timeout(timeout).query(&[("q",text),("langpair",&format!("{source}|{target}"))]),"mymemory"),
"lingva" if text.contains('/')=>(http.post(format!("{url}/api/graphql")).timeout(timeout).json(&json!({"query":"query ($source: String, $target: String, $text: String!) { translation(source: $source, target: $target, query: $text) { target { text } } }","variables":{"source":source,"target":target,"text":text}})),"lingva-graphql"),
"lingva"=>{let mut u=reqwest::Url::parse(&format!("{url}/api/v1/")).map_err(|_|"Lingva 地址无效")?;u.path_segments_mut().map_err(|_|"Lingva 地址无效")?.pop_if_empty().push(source).push(target).push(text);(http.get(u).timeout(timeout),"lingva")},
"libretranslate"=>(http.post(format!("{url}/translate")).timeout(timeout).json(&json!({"q":text,"source":source,"target":target,"format":"text","api_key":secret})),"libretranslate"),
"deepl"=>{let mut body=json!({"text":[text],"target_lang":target.to_uppercase()});if source!="auto"{body["source_lang"]=json!(source.to_uppercase());}(http.post(format!("{url}/translate")).timeout(std::time::Duration::from_secs(90)).header("Authorization",format!("DeepL-Auth-Key {secret}")).json(&body),"deepl")},
_=>return Err("翻译接口无效".into())})
}
fn parse_text_response(protocol: &str, v: &Value) -> Result<String, String> {
    let text = match protocol {
        "google" => v[0]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|x| x[0].as_str())
                    .collect::<Vec<_>>()
                    .join("")
            })
            .unwrap_or_default(),
        "mymemory" => {
            let code = v["responseStatus"]
                .as_u64()
                .or_else(|| v["responseStatus"].as_str().and_then(|s| s.parse().ok()))
                .unwrap_or(0);
            if code != 200 {
                return Err(
                    if v["quotaFinished"].as_bool().unwrap_or(false) || code == 429 {
                        "MyMemory 当日额度已用尽或服务限流"
                    } else {
                        "MyMemory 拒绝了请求，请检查语言方向或文本长度"
                    }
                    .into(),
                );
            }
            html_escape::decode_html_entities(
                v["responseData"]["translatedText"].as_str().unwrap_or(""),
            )
            .into_owned()
        }
        "lingva" => v["translation"].as_str().unwrap_or("").to_owned(),
        "lingva-graphql" => {
            if v["errors"].as_array().is_some_and(|a| !a.is_empty()) {
                return Err("Lingva GraphQL 返回错误，请检查实例状态和语言".into());
            }
            v["data"]["translation"]["target"]["text"]
                .as_str()
                .unwrap_or("")
                .to_owned()
        }
        "libretranslate" => v["translatedText"].as_str().unwrap_or("").to_owned(),
        "deepl" => v["translations"][0]["text"]
            .as_str()
            .unwrap_or("")
            .to_owned(),
        _ => return Err("翻译响应类型无效".into()),
    };
    if text.trim().is_empty() {
        Err("服务返回空译文，请检查模型或实例状态".into())
    } else {
        Ok(text)
    }
}

pub fn direct_vision(
    id: &str,
    image: &str,
    source: &str,
    target: &str,
    c: &Value,
) -> Result<Value, String> {
    direct_vision_with_library(id, image, source, target, c, None)
}
pub fn direct_vision_with_library(
    id: &str,
    image: &str,
    source: &str,
    target: &str,
    c: &Value,
    library: Option<&str>,
) -> Result<Value, String> {
    direct_vision_with_context(id, image, source, target, c, library, None)
}
pub fn direct_vision_with_context(
    id: &str,
    image: &str,
    source: &str,
    target: &str,
    c: &Value,
    library: Option<&str>,
    session: Option<&str>,
) -> Result<Value, String> {
    let instruction=format!("Read the {} text in this image and translate into {}. Return ONLY a JSON object with string fields source and translated. Preserve references and equations.",language(source),language(target));
    let context = if c["result_context_enabled"] == true {
        session
            .map(|label| {
                crate::translation_context::prepare(label, source, target, id, library, "")
            })
            .transpose()?
    } else {
        None
    };
    let hint = format!(
        "{}{}",
        context
            .as_ref()
            .map(|(_, hint)| hint.replace(
                "Output only the translation of the current segment below.",
                "Follow the current image task below."
            ))
            .unwrap_or_default(),
        crate::glossary::direction_hint_with_library(source, target, library)?
    );
    let raw = api_with_terms(id, &instruction, target, Some(image), c, &hint)?;
    let start = raw.find('{').ok_or("图片模型没有返回有效的原文与译文")?;
    let end = raw.rfind('}').ok_or("图片模型没有返回有效的原文与译文")?;
    let v: Value = serde_json::from_str(&raw[start..=end])
        .map_err(|_| "图片模型返回格式无效，请关闭直接图译后重试")?;
    if !v["source"].as_str().is_some_and(|s| !s.trim().is_empty())
        || !v["translated"]
            .as_str()
            .is_some_and(|s| !s.trim().is_empty())
    {
        return Err("图片模型未返回原文与译文".into());
    }
    if let Some((ticket, _)) = context {
        crate::translation_context::finish(
            ticket,
            v["source"].as_str().unwrap(),
            v["translated"].as_str().unwrap(),
        );
    }
    Ok(v)
}

fn provider_code<'a>(code: &'a str, provider: &str, target: bool) -> &'a str {
    match (code, provider, target) {
        ("zh", "google" | "mymemory", _) => "zh-CN",
        ("zht", "google" | "mymemory", _) => "zh-TW",
        ("zt", "argos", _) => "zt",
        ("pb", _, _) => "pt-BR",
        ("nb", "deepl", _) => "NB",
        ("pt", "deepl", true) => "PT-PT",
        ("en", "deepl", true) => "EN-US",
        _ => code,
    }
}
pub fn audit(id: &str) -> Value {
    if !ENGINES.contains(&id) || ["hymt", "hymt3", "argos"].contains(&id) {
        return json!({"provider":id,"status":"unsupported"});
    }
    let c = match crate::config::read() {
        Ok(v) => v,
        Err(e) => return json!({"provider":id,"status":"config_error","error":e}),
    };
    if !["google", "mymemory"].contains(&id) {
        let p = match clean_profile(id, &c["api_providers"][id]) {
            Ok(v) => v,
            Err(e) => return json!({"provider":id,"status":"needs_configuration","error":e}),
        };
        if !["lingva", "libretranslate"].contains(&id)
            && key(id, p["url"].as_str().unwrap()).is_empty()
        {
            return json!({"provider":id,"status":"needs_key"});
        }
        if ["openai", "openai-compatible", "gemini", "anthropic"].contains(&id)
            && p["model"].as_str().unwrap_or("").is_empty()
        {
            return json!({"provider":id,"status":"needs_model"});
        }
    }
    let start = std::time::Instant::now();
    match translate("Physics studies matter and energy.", "en", "zh", id, &c) {
        Ok(text) => {
            json!({"provider":id,"status":"ok","elapsed_ms":start.elapsed().as_millis(),"sample":text})
        }
        Err(e) => {
            json!({"provider":id,"status":"unavailable","elapsed_ms":start.elapsed().as_millis(),"error":e})
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn body(r: &reqwest::blocking::Request) -> Value {
        serde_json::from_slice(r.body().unwrap().as_bytes().unwrap()).unwrap()
    }
    #[test]
    fn llm_text_and_image_protocols() {
        let http = client(true).unwrap();
        for (id, route, header, protocol) in [
            ("openai", "/v1/responses", "authorization", "responses"),
            (
                "openai-compatible",
                "/v1/chat/completions",
                "authorization",
                "chat",
            ),
            (
                "gemini",
                "/v1/models/gemini-test:generateContent",
                "x-goog-api-key",
                "gemini",
            ),
            ("anthropic", "/v1/messages", "x-api-key", "anthropic"),
        ] {
            for image in [None, Some("aW1hZ2U=")] {
                let model = if id == "gemini" {
                    "models/gemini-test"
                } else {
                    "models/custom-name"
                };
                let (r, p) = build_api_request(
                    &http,
                    id,
                    "Translate test",
                    model,
                    "http://127.0.0.1:1234/v1",
                    "synthetic",
                    image,
                )
                .unwrap();
                assert_eq!(p, protocol);
                let r = r.build().unwrap();
                assert_eq!(r.url().path(), route);
                assert!(r.headers().contains_key(header));
                let b = body(&r);
                assert!(b.get("temperature").is_none());
                if id == "openai" {
                    assert_eq!(b["store"], false);
                }
                if id == "openai-compatible" {
                    assert_eq!(b["model"], "models/custom-name");
                }
                if let Some(_) = image {
                    assert!(serde_json::to_string(&b).unwrap().contains("aW1hZ2U="));
                }
            }
        }
    }
    #[test]
    fn free_service_requests_preserve_codes_and_paths() {
        let h = client(true).unwrap();
        let (r, _) = build_text_request(&h, "google", "Hello", "en", "zh", "", "").unwrap();
        let r = r.build().unwrap();
        assert!(r
            .url()
            .query_pairs()
            .any(|(k, v)| k == "tl" && v == "zh-CN"));
        let (r, p) =
            build_text_request(&h, "lingva", "a/b", "en", "zh", "https://test.example", "")
                .unwrap();
        assert_eq!(p, "lingva-graphql");
        assert_eq!(body(&r.build().unwrap())["variables"]["text"], "a/b");
        let (r, _) = build_text_request(
            &h,
            "lingva",
            "Hello world",
            "en",
            "zh",
            "https://test.example",
            "",
        )
        .unwrap();
        assert_eq!(
            r.build().unwrap().url().path(),
            "/api/v1/en/zh/Hello%20world"
        );
        let (r, _) = build_text_request(
            &h,
            "libretranslate",
            "Hello",
            "auto",
            "zh",
            "https://test.example",
            "",
        )
        .unwrap();
        assert_eq!(body(&r.build().unwrap())["target"], "zh");
        let (r, _) = build_text_request(
            &h,
            "deepl",
            "Hello",
            "auto",
            "en",
            "https://api-free.deepl.com/v2",
            "synthetic",
        )
        .unwrap();
        let r = r.build().unwrap();
        assert_eq!(r.headers()["authorization"], "DeepL-Auth-Key synthetic");
        assert_eq!(body(&r)["target_lang"], "EN-US");
        assert!(body(&r).get("source_lang").is_none());
    }
    #[test]
    fn response_errors_never_become_translations() {
        assert!(parse_text_response("mymemory",&json!({"responseStatus":429,"quotaFinished":true,"responseData":{"translatedText":"RATE LIMIT"}})).is_err());
        assert_eq!(parse_text_response("mymemory",&json!({"responseStatus":200,"responseData":{"translatedText":"A &amp; B &#x4E2D;"}})).unwrap(),"A & B 中");
        assert!(parse_text_response("libretranslate", &json!({})).is_err());
        assert!(parse_text_response("lingva-graphql", &json!({"errors":[{}]})).is_err());
        assert!(content(
            &json!({"choices":[{"finish_reason":"length","message":{"content":"partial"}}]}),
            "chat"
        )
        .is_err());
        assert_eq!(content(&json!({"candidates":[{"content":{"parts":[{"thought":true,"text":"internal"},{"text":"译文"}]}}]}),"gemini").unwrap(),"译文");
        assert_eq!(content(&json!({"output":[{"type":"message","content":[{"type":"output_text","text":"译文"}]}]}),"responses").unwrap(),"译文");
        assert_eq!(
            content(
                &json!({"content":[{"type":"text","text":"译文"}]}),
                "anthropic"
            )
            .unwrap(),
            "译文"
        );
    }
    #[test]
    fn status_errors_are_bounded_and_do_not_leak_bodies() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
        };
        for status in [401, 403, 404, 429, 456, 502] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let server = std::thread::spawn(move || {
                let (mut s, _) = listener.accept().unwrap();
                let mut buf = [0; 4096];
                let _ = s.read(&mut buf);
                let body = b"do-not-leak-synthetic-secret";
                let _ = write!(
                    s,
                    "HTTP/1.1 {status} Error\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = s.write_all(body);
            });
            let error = response(client(true).unwrap().get(format!("http://{addr}"))).unwrap_err();
            assert!(error.contains(&status.to_string()));
            assert!(!error.contains("do-not-leak"));
            server.join().unwrap();
        }
    }
    #[test]
    fn local_model_requests_reuse_the_preload_connection_pool() {
        use std::{io::{Read, Write}, net::TcpListener, time::Duration};
        let listener=TcpListener::bind("127.0.0.1:0").unwrap();
        let addr=listener.local_addr().unwrap();
        let server=std::thread::spawn(move||{
            let mut served=0;
            while served<2 {
                let (mut socket,peer)=listener.accept().unwrap();
                socket.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
                loop {
                    let mut headers=Vec::new();let mut byte=[0];
                    while !headers.ends_with(b"\r\n\r\n") {
                        match socket.read(&mut byte) {Ok(1)=>headers.push(byte[0]),_=>break}
                    }
                    if !headers.ends_with(b"\r\n\r\n") {break;}
                    let body=format!("{{\"peer\":{}}}",peer.port());
                    write!(socket,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: keep-alive\r\n\r\n{}",body.len(),body).unwrap();
                    served+=1;if served==2 {return;}
                }
            }
        });
        let first=response(client(true).unwrap().get(format!("http://{addr}/preload"))).unwrap();
        let second=response(client(true).unwrap().get(format!("http://{addr}/translate"))).unwrap();
        server.join().unwrap();
        assert_eq!(first["peer"],second["peer"],"Dropping a request's client clone must not drop the preload connection pool");
    }
}
