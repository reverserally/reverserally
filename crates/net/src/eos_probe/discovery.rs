//! EOS search handles and callback storage live only on the SDK owner thread.
use super::*;
use crate::eos::{
    discovery::{BUCKET, LIMIT, Selection},
    roster::Setup,
};

pub struct Search {
    // Release the platform before callback storage, including cancellation.
    client: SessionClient,
    handle: EOS_HLobbySearch,
    result: Box<Option<EOS_EResult>>,
    started: bool,
    probes: Option<super::discovery_ping::Transport>,
    rows: Option<Vec<Selection>>,
}
unsafe extern "C" fn found(info: *const EOS_LobbySearch_FindCallbackInfo) {
    unsafe {
        *(*info).ClientData.cast::<Option<EOS_EResult>>() = Some((*info).ResultCode);
    }
}
impl Search {
    pub fn open(options: &crate::eos::Options) -> Result<Self> {
        let client = SessionClient::open_socket(
            &options.library,
            options.read_config()?,
            &options.cache,
            false,
            "ReverseRallyDiscovery1",
            false,
        )?;
        let mut search = Self {
            client,
            handle: ptr::null_mut(),
            result: Box::default(),
            started: false,
            probes: None,
            rows: None,
        };
        let lobby =
            unsafe { (search.client.api.EOS_Platform_GetLobbyInterface)(search.client.platform) };
        ensure!(!lobby.is_null(), "EOS Lobby service unavailable");
        search.client.check(
            unsafe {
                (search.client.api.EOS_Lobby_CreateLobbySearch)(
                    lobby,
                    &EOS_Lobby_CreateLobbySearchOptions {
                        ApiVersion: EOS_LOBBY_CREATELOBBYSEARCH_API_LATEST as i32,
                        MaxResults: LIMIT,
                    },
                    &mut search.handle,
                )
            },
            "Create public race search",
        )?;
        search.parameter(EOS_LOBBY_SEARCH_BUCKET_ID, BUCKET)?;
        search.parameter(b"rr_protocol\0", crate::lan::PROTOCOL)?;
        Ok(search)
    }
    fn parameter(&self, key: &[u8], value: &str) -> Result<()> {
        let value = CString::new(value)?;
        let mut data: EOS_Lobby_AttributeData = unsafe { std::mem::zeroed() };
        data.ApiVersion = EOS_LOBBY_ATTRIBUTEDATA_API_LATEST as i32;
        data.Key = key.as_ptr().cast();
        data.ValueType = EOS_EAttributeType_EOS_AT_STRING;
        data.Value.AsUtf8 = value.as_ptr();
        self.client.check(
            unsafe {
                (self.client.api.EOS_LobbySearch_SetParameter)(
                    self.handle,
                    &EOS_LobbySearch_SetParameterOptions {
                        ApiVersion: EOS_LOBBYSEARCH_SETPARAMETER_API_LATEST as i32,
                        Parameter: &data,
                        ComparisonOp: EOS_EComparisonOp_EOS_CO_EQUAL,
                    },
                )
            },
            "Set public search filter",
        )
    }
    pub fn tick(&mut self) -> Result<Option<Vec<Selection>>> {
        self.client.tick()?;
        if let Some(rows) = &mut self.rows {
            if let Some(probes) = &mut self.probes {
                probes.tick(&self.client);
                probes.update(rows);
            }
            return Ok(Some(rows.clone()));
        }
        if !self.started && !self.client.local.is_null() {
            self.started = true;
            unsafe {
                (self.client.api.EOS_LobbySearch_Find)(
                    self.handle,
                    &EOS_LobbySearch_FindOptions {
                        ApiVersion: EOS_LOBBYSEARCH_FIND_API_LATEST as i32,
                        LocalUserId: self.client.local,
                    },
                    (&mut *self.result as *mut Option<EOS_EResult>).cast(),
                    Some(found),
                );
            }
        }
        let Some(result) = self.result.take() else {
            return Ok(None);
        };
        self.client.reusable = true;
        self.client.check(
            result,
            "Search public races (check connection and EOS Lobby search permission; retry)",
        )?;
        let count = unsafe {
            (self.client.api.EOS_LobbySearch_GetSearchResultCount)(
                self.handle,
                &EOS_LobbySearch_GetSearchResultCountOptions {
                    ApiVersion: EOS_LOBBYSEARCH_GETSEARCHRESULTCOUNT_API_LATEST as i32,
                },
            )
        };
        let mut rows = Vec::new();
        for index in 0..count.min(LIMIT) {
            let mut details = ptr::null_mut();
            let result = unsafe {
                (self.client.api.EOS_LobbySearch_CopySearchResultByIndex)(
                    self.handle,
                    &EOS_LobbySearch_CopySearchResultByIndexOptions {
                        ApiVersion: EOS_LOBBYSEARCH_COPYSEARCHRESULTBYINDEX_API_LATEST as i32,
                        LobbyIndex: index,
                    },
                    &mut details,
                )
            };
            if result != EOS_EResult_EOS_Success {
                continue;
            }
            let row = self.client.advertisement(details);
            unsafe {
                (self.client.api.EOS_LobbyDetails_Release)(details);
            }
            // An incomplete/stale/malformed advertisement cannot poison the list.
            if let Ok(row) = row {
                rows.push(row);
            }
        }
        rows.sort_by_key(|r| r.name());
        rows.dedup_by(|a, b| a.invitation.lobby == b.invitation.lobby);
        // Ping failure never hides otherwise usable advertisements.
        match super::discovery_ping::Transport::browser(&self.client, &mut rows) {
            Ok(probes) => self.probes = Some(probes),
            Err(_) => {
                for row in &mut rows {
                    row.ping = crate::eos::discovery_ping::Status::Unavailable;
                }
            }
        }
        self.rows = Some(rows.clone());
        Ok(Some(rows))
    }
    pub fn finished(&self) -> bool {
        self.rows.is_some() && self.probes.as_ref().is_none_or(|p| p.finished())
    }
}
impl Drop for Search {
    fn drop(&mut self) {
        if let Some(probes) = &mut self.probes {
            probes.close(&self.client);
        }
        if !self.handle.is_null() {
            unsafe {
                (self.client.api.EOS_LobbySearch_Release)(self.handle);
            }
        }
        // No Find callback exists before the first tick. Completed searches can
        // hand their authenticated platform to refresh or join without a relogin.
        self.client.reusable |= !self.started || self.result.is_some();
    }
}
impl Client {
    pub(super) fn lobby_setup(&self, details: EOS_HLobbyDetails) -> Result<Option<Setup>> {
        let Some(count) = self.lobby_attribute(details, None, "rr_setup_count")? else {
            return Ok(None);
        };
        let count: usize = count.parse()?;
        ensure!((1..=32).contains(&count), "Invalid setup chunk count");
        let mut hex = String::new();
        for i in 0..count {
            hex.push_str(
                &self
                    .lobby_attribute(details, None, &format!("rr_setup_{i}"))?
                    .context("Incomplete setup")?,
            );
        }
        let setup: Setup = serde_json::from_slice(&crate::reference::unhex(&hex)?)?;
        setup.validate()?;
        Ok(Some(setup))
    }
    pub(super) fn advertisement(&self, details: EOS_HLobbyDetails) -> Result<Selection> {
        let mut info = ptr::null_mut();
        self.check(
            unsafe {
                (self.api.EOS_LobbyDetails_CopyInfo)(
                    details,
                    &EOS_LobbyDetails_CopyInfoOptions {
                        ApiVersion: EOS_LOBBYDETAILS_COPYINFO_API_LATEST as i32,
                    },
                    &mut info,
                )
            },
            "Read lobby details",
        )?;
        let result = (|| -> Result<Selection> {
            ensure!(!info.is_null(), "Missing lobby details");
            let info = unsafe { &*info };
            ensure!(
                info.PermissionLevel == EOS_ELobbyPermissionLevel_EOS_LPL_PUBLICADVERTISED,
                "Lobby is now private. Refresh public races."
            );
            ensure!(
                self.lobby_attribute(details, None, "rr_protocol")?
                    .as_deref()
                    == Some(crate::lan::PROTOCOL),
                "Incompatible race protocol"
            );
            ensure!(!info.LobbyId.is_null(), "Missing lobby ID");
            let lobby = unsafe { CStr::from_ptr(info.LobbyId) }.to_str()?;
            let owner = unsafe {
                (self.api.EOS_LobbyDetails_GetLobbyOwner)(
                    details,
                    &EOS_LobbyDetails_GetLobbyOwnerOptions {
                        ApiVersion: EOS_LOBBYDETAILS_GETLOBBYOWNER_API_LATEST as i32,
                    },
                )
            };
            let mut text = [0 as std::ffi::c_char; 33];
            let mut length = text.len() as i32;
            self.check(
                unsafe {
                    (self.api.EOS_ProductUserId_ToString)(owner, text.as_mut_ptr(), &mut length)
                },
                "Read race host",
            )?;
            let host = unsafe { CStr::from_ptr(text.as_ptr()) }.to_str()?;
            let socket = self
                .lobby_attribute(details, None, "rr_socket")?
                .context("Missing race socket")?;
            let invitation = format!("rreos2://{host}#{socket}#{lobby}").parse()?;
            let setup = self
                .lobby_setup(details)?
                .context("Host setup is not published yet")?;
            let members = unsafe {
                (self.api.EOS_LobbyDetails_GetMemberCount)(
                    details,
                    &EOS_LobbyDetails_GetMemberCountOptions {
                        ApiVersion: EOS_LOBBYDETAILS_GETMEMBERCOUNT_API_LATEST as i32,
                    },
                )
            };
            ensure!(
                members as usize <= crate::lan::MEMBER_LIMIT
                    && info.AvailableSlots as usize <= crate::lan::MEMBER_LIMIT,
                "Invalid public race capacity"
            );
            Ok(Selection {
                ping_socket: self.lobby_attribute(details, None, "rr_ping")?.filter(|s| {
                    s.len() == 32
                        && s.starts_with('P')
                        && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
                }),
                ping: Default::default(),
                invitation,
                setup,
                members,
                available: info.AvailableSlots,
            })
        })();
        unsafe {
            (self.api.EOS_LobbyDetails_Info_Release)(info);
        }
        result
    }
}
