async fn fetch(Query(params): Query<Target>) {
    reqwest::get(params.url).await.unwrap();
}

async fn proxy(Json(target): Json<Target>) {
    let client = reqwest::Client::new();
    client.post(&target.url).send().await.unwrap();
}

async fn hook(web::Json(target): web::Json<Target>) {
    let client = reqwest::Client::builder().build().unwrap();
    client.get(format!("{}/ping", target.url)).send().await.unwrap();
}

async fn blocking_fetch(Form(form): Form<Target>) {
    reqwest::blocking::get(&form.url).unwrap();
}

async fn from_env() {
    let base = std::env::var("UPSTREAM").unwrap();
    reqwest::Client::new().request(Method::GET, base).send().await.unwrap();
}

#[get("/fetch/<url>")]
async fn rocket_fetch(url: &str) {
    reqwest::get(url).await.unwrap();
}
