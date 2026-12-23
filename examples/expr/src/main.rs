use topcoat::{
    Result,
    asset::{AssetBundle, RouterBuilderAssetExt},
    context::Cx,
    router::{module_router, page},
    runtime::{self, expr},
    view::{View, view},
};

#[tokio::main]
async fn main() {
    let router = module_router!()
        .assets(AssetBundle::load().unwrap())
        .build();

    topcoat::start(router).await.unwrap();
}

#[page]
async fn home(cx: &Cx) -> Result<impl View> {
    let step = 5;
    let items = vec!["apple".to_owned(), "pear".to_owned()];

    Ok(view! {
        <!DOCTYPE html>
        <html>
            <head>
                <script type="module" src=(runtime::script!())></script>
            </head>
            <body>
                <p title=(expr!(1 + 2))>"One plus two"</p>
                <p title=(expr!(step * 2))>"Two steps"</p>
                <p title=(expr!(items.len()))>"Number of items"</p>
                <p>"Step plus one: " (expr!(step + 1))</p>
            </body>
        </html>
    })
}
