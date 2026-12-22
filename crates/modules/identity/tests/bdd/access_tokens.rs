//! Steps of the personal tokens (E1-12).

use ceiba_identity::application::ports::AccessTokenRepository;
use ceiba_identity::application::{
    AuthenticateAccessToken, AuthenticateAccessTokenError, CreateAccessToken,
    CreateAccessTokenError, ForgetEndedAccessTokens, ListAccessTokens, RevokeAccessToken,
    RevokeAccessTokenError, TokenBearer,
};
use ceiba_identity::domain::{AccessLevel, AccessTokenStatus, AccountId};
use cucumber::{given, then, when};

use crate::IdentityWorld;
use crate::steps::{account_named, organization, organizations};

async fn actor(world: &IdentityWorld, username: &str) -> AccountId {
    account_named(world, username).await.id()
}

async fn authenticate(
    world: &IdentityWorld,
    token: &str,
) -> Result<TokenBearer, AuthenticateAccessTokenError> {
    AuthenticateAccessToken::new(
        &world.accounts,
        &organizations(world),
        &world.access_tokens,
        &world.tokens,
        &world.clock,
    )
    .execute(token)
    .await
}

#[when(expr = "{string} crea el token {string} con el acceso {string}")]
async fn creates(world: &mut IdentityWorld, username: String, name: String, access: String) {
    let actor = actor(world, &username).await;
    let created = CreateAccessToken::new(
        &world.accounts,
        &organizations(world),
        &world.access_tokens,
        &world.tokens,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(
        actor,
        organization(world),
        &name,
        AccessLevel::from_id(&access).unwrap(),
    )
    .await;
    world.token_creation = Some(created.map(|created| {
        world.handed_tokens.insert(
            name,
            (created.token.expose().to_owned(), created.summary.id),
        );
    }));
}

#[given(expr = "que {string} creó el token {string} con el acceso {string}")]
async fn has_created(world: &mut IdentityWorld, username: String, name: String, access: String) {
    creates(world, username, name, access).await;
    assert_eq!(world.token_creation, Some(Ok(())));
}

#[when(expr = "{string} revoca el token {string}")]
async fn revokes(world: &mut IdentityWorld, username: String, name: String) {
    let actor = actor(world, &username).await;
    let id = world.handed_tokens[&name].1;
    let answer = RevokeAccessToken::new(
        &world.access_tokens,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(actor, organization(world), id)
    .await;
    world.token_revocation = Some(answer);
}

#[given(expr = "que {string} revocó el token {string}")]
async fn has_revoked(world: &mut IdentityWorld, username: String, name: String) {
    revokes(world, username, name).await;
    assert_eq!(world.token_revocation, Some(Ok(())));
}

#[when("el servidor limpia los tokens terminados")]
async fn server_forgets(world: &mut IdentityWorld) {
    ForgetEndedAccessTokens::new(&world.access_tokens, &world.clock)
        .execute()
        .await
        .unwrap();
}

#[then(expr = "con el token {string} se entra como {string} con el acceso {string}")]
async fn acts_as(world: &mut IdentityWorld, name: String, username: String, access: String) {
    let expected = TokenBearer {
        account_id: actor(world, &username).await,
        organization_id: organization(world),
        access: AccessLevel::from_id(&access).unwrap(),
    };
    let token = world.handed_tokens[&name].0.clone();
    assert!(token.starts_with("ceiba_"), "{token}");
    assert_eq!(authenticate(world, &token).await, Ok(expected));
}

#[then(expr = "el token {string} ya no deja entrar")]
async fn no_longer_works(world: &mut IdentityWorld, name: String) {
    let token = world.handed_tokens[&name].0.clone();
    does_not_work(world, token).await;
}

#[then(expr = "el token personal {string} no deja entrar")]
async fn does_not_work(world: &mut IdentityWorld, token: String) {
    assert_eq!(
        authenticate(world, &token).await,
        Err(AuthenticateAccessTokenError::InvalidToken)
    );
}

#[then(expr = "lo guardado del token {string} no contiene el token")]
async fn stored_hides_the_token(world: &mut IdentityWorld, name: String) {
    let (token, id) = &world.handed_tokens[&name];
    let stored = world.access_tokens.find_by_id(*id).await.unwrap().unwrap();
    assert!(!stored.token_hash().as_str().contains(token));
    let shown = format!("{stored:?}{:?}", world.access_tokens.stored_events());
    assert!(!shown.contains(token), "{shown}");
}

#[then("el token se rechaza por su nombre")]
async fn refused_for_its_name(world: &mut IdentityWorld) {
    assert!(matches!(
        world.token_creation,
        Some(Err(CreateAccessTokenError::Name(_)))
    ));
}

#[then("el token se rechaza porque no está permitido")]
async fn refused_as_not_allowed(world: &mut IdentityWorld) {
    assert_eq!(
        world.token_creation,
        Some(Err(CreateAccessTokenError::NotAllowed))
    );
}

#[then("la revocación se rechaza porque ese token no es suyo")]
async fn refused_as_not_theirs(world: &mut IdentityWorld) {
    assert_eq!(
        world.token_revocation,
        Some(Err(RevokeAccessTokenError::NotYourToken))
    );
}

async fn list(world: &IdentityWorld, username: &str) -> Vec<String> {
    ListAccessTokens::new(&world.accounts, &world.access_tokens, &world.clock)
        .execute(actor(world, username).await, organization(world))
        .await
        .unwrap()
        .into_iter()
        .map(|token| {
            let status = match token.status {
                AccessTokenStatus::Active => "active",
                AccessTokenStatus::PasswordChanged => "password_changed",
                AccessTokenStatus::Revoked => "revoked",
                AccessTokenStatus::Expired => "expired",
            };
            format!("{}: {status}", token.name)
        })
        .collect()
}

#[then(expr = "los tokens de {string} son {string}")]
async fn tokens_are(world: &mut IdentityWorld, username: String, expected: String) {
    assert_eq!(list(world, &username).await.join(", "), expected);
}

#[then(expr = "{string} no tiene tokens")]
async fn has_no_tokens(world: &mut IdentityWorld, username: String) {
    assert!(list(world, &username).await.is_empty());
}
