use topcoat::{
    Result,
    context::Cx,
    router::{module_router, page},
    runtime::expr,
    view::{View, view},
};

#[tokio::main]
async fn main() {
    topcoat::start(module_router!().build()).await.unwrap();
}

#[page]
async fn home(cx: &Cx) -> Result<impl View> {
    let step = 5;
    let items = vec!["apple".to_owned(), "pear".to_owned()];

    Ok(view! {
        <!DOCTYPE html>
        <html>
            <body>
                <p title=(expr!(1 + 2))>"One plus two"</p>
                <p title=(expr!(step * 2))>"Two steps"</p>
                <p title=(expr!(items.len()))>"Number of items"</p>
            </body>
        </html>
    })
}
