mod handle_inertia_requests;

use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::models::User;

pub use handle_inertia_requests::HandleInertiaRequests;

#[middleware]
pub async fn example_middleware(request: Request, next: Next) -> Response {
    next.run(request).await
}

/// Shares the logged-in user with every view rendered during the request,
/// so the layout can show the user menu (or the login link for guests),
/// plus the current path for the nav's active link.
#[middleware]
pub async fn share_user(request: Request, next: Next) -> laravel::Result<Response> {
    let user: Option<User> = request.user().await?;

    laravel::view::share("user", user);
    laravel::view::share("current_path", request.path().to_string());

    Ok(next.run(request).await)
}
