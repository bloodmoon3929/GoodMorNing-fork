//! What every request handler shares: the database pool, the settings,
//! HTTP clients for the local AI worker and for outside services, the
//! per-member request locks, and what social login keeps in memory.

use std::sync::Arc;

use sqlx::PgPool;
use tokio::sync::Semaphore;

use crate::config::AppConfig;
use crate::constant::GoodsLimit;
use crate::model::SeedCatalog;
use crate::service::goods_catalog::prepareSeedCatalog;
use crate::service::login_memory::{ProviderTokens, SignupTickets};
use crate::service::member_lock::MemberLocks;

#[derive(Clone)]
pub struct AppState {
    databasePool: PgPool,
    appConfig: Arc<AppConfig>,
    workerClient: reqwest::Client,
    externalClient: reqwest::Client,
    memberLocks: MemberLocks,
    signupTickets: SignupTickets,
    providerTokens: ProviderTokens,
    seedCatalog: Arc<SeedCatalog>,
    searchSlots: Arc<Semaphore>,
}

impl AppState {
    pub fn new(databasePool: PgPool, appConfig: AppConfig) -> Self {
        let seedCatalog = Arc::new(prepareSeedCatalog(appConfig.getSeedProductsPath()));
        Self {
            databasePool, appConfig: Arc::new(appConfig), workerClient: reqwest::Client::new(),
            externalClient: buildExternalClient(), memberLocks: MemberLocks::default(),
            signupTickets: SignupTickets::default(), providerTokens: ProviderTokens::default(), seedCatalog,
            searchSlots: Arc::new(Semaphore::new(GoodsLimit::SearchConcurrency.getCount())),
        }
    }

    pub fn getDatabasePool(&self) -> &PgPool {
        &self.databasePool
    }

    pub fn getAppConfig(&self) -> &AppConfig {
        &self.appConfig
    }

    pub fn getWorkerClient(&self) -> &reqwest::Client {
        &self.workerClient
    }

    /// For social providers and the search service: no redirects, no
    /// proxies from the environment (Python: `trust_env=False`).
    pub fn getExternalClient(&self) -> &reqwest::Client {
        &self.externalClient
    }

    /// Serialises each member's requests (see `request_guard`).
    pub fn getMemberLocks(&self) -> &MemberLocks {
        &self.memberLocks
    }

    pub fn getSignupTickets(&self) -> &SignupTickets {
        &self.signupTickets
    }

    pub fn getProviderTokens(&self) -> &ProviderTokens {
        &self.providerTokens
    }

    pub fn getSeedCatalog(&self) -> &SeedCatalog {
        &self.seedCatalog
    }

    /// At most two photo searches run at once (server-wide).
    pub fn getSearchSlots(&self) -> &Arc<Semaphore> {
        &self.searchSlots
    }
}

fn buildExternalClient() -> reqwest::Client {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .build()
        .unwrap_or_default()
}
