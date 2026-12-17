//! Atomic EOS lobby setup attributes and independently owned member readiness.
use super::*;
use crate::eos::roster::{Control, Member, Setup, View};

#[derive(Default)]
pub(super) struct Metadata {
    notifications: [EOS_NotificationId; 2],
    result: Box<Option<EOS_EResult>>,
    pending: Option<(String, String, Instant)>,
    published: (String, String),
    pending_public: Option<bool>,
    published_public: Option<bool>,
    polled: Option<Instant>,
}
impl Metadata {
    pub(super) fn callbacks_complete(&self) -> bool {
        self.pending.is_none() || self.result.is_some()
    }
    fn complete(&mut self) -> std::result::Result<(), EOS_EResult> {
        if let Some(result) = self.result.take() {
            // Reapplying metadata that EOS already holds is a completed update,
            // not a permissions failure. Keep this exception local to updates.
            if result != EOS_EResult_EOS_Success && result != EOS_EResult_EOS_NoChange {
                return Err(result);
            }
            if let Some((setup, member, _)) = self.pending.take() {
                self.published = (setup, member);
                self.published_public = self.pending_public.take();
            }
        }
        Ok(())
    }

    fn publication(&self, mut setup: String, mut member: String) -> Option<(String, String)> {
        // None in Control suspends publication; publish() does not remove an
        // attribute for an empty string. In particular, a returning guest has
        // no readiness request until the host publishes the next race setup.
        if setup.is_empty() {
            setup.clone_from(&self.published.0);
        }
        if member.is_empty() {
            member.clone_from(&self.published.1);
        }
        let desired = (setup, member);
        (self.pending.is_none() && self.published != desired).then_some(desired)
    }
    fn visibility_changed(&self, public: Option<bool>) -> bool {
        self.pending.is_none() && public.is_some() && public != self.published_public
    }
}
unsafe extern "C" fn updated(info: *const EOS_Lobby_UpdateLobbyCallbackInfo) {
    unsafe {
        *(*info).ClientData.cast::<Option<EOS_EResult>>() = Some((*info).ResultCode);
    }
}
unsafe extern "C" fn lobby_changed(_: *const EOS_Lobby_LobbyUpdateReceivedCallbackInfo) {}
unsafe extern "C" fn member_changed(_: *const EOS_Lobby_LobbyMemberUpdateReceivedCallbackInfo) {}

impl Lobby {
    pub(super) fn subscribe_metadata(&mut self) -> Result<()> {
        unsafe {
            self.metadata.notifications[0] =
                (self.client.api.EOS_Lobby_AddNotifyLobbyUpdateReceived)(
                    self.handle,
                    &EOS_Lobby_AddNotifyLobbyUpdateReceivedOptions {
                        ApiVersion: EOS_LOBBY_ADDNOTIFYLOBBYUPDATERECEIVED_API_LATEST as i32,
                    },
                    ptr::null_mut(),
                    Some(lobby_changed),
                );
            self.metadata.notifications[1] =
                (self.client.api.EOS_Lobby_AddNotifyLobbyMemberUpdateReceived)(
                    self.handle,
                    &EOS_Lobby_AddNotifyLobbyMemberUpdateReceivedOptions {
                        ApiVersion: EOS_LOBBY_ADDNOTIFYLOBBYMEMBERUPDATERECEIVED_API_LATEST as i32,
                    },
                    ptr::null_mut(),
                    Some(member_changed),
                );
        }
        ensure!(
            self.metadata.notifications.iter().all(|id| *id != 0),
            "Cannot subscribe to lobby setup updates"
        );
        Ok(())
    }
    pub(super) fn unsubscribe_metadata(&self) {
        unsafe {
            if self.metadata.notifications[0] != 0 {
                (self.client.api.EOS_Lobby_RemoveNotifyLobbyUpdateReceived)(
                    self.handle,
                    self.metadata.notifications[0],
                );
            }
            if self.metadata.notifications[1] != 0 {
                (self
                    .client
                    .api
                    .EOS_Lobby_RemoveNotifyLobbyMemberUpdateReceived)(
                    self.handle,
                    self.metadata.notifications[1],
                );
            }
        }
    }
    pub fn user_text(&self, id: usize) -> Result<String> {
        let mut bytes = [0 as std::ffi::c_char; 33];
        let mut length = bytes.len() as i32;
        self.client.check(
            unsafe {
                (self.client.api.EOS_ProductUserId_ToString)(
                    id as EOS_ProductUserId,
                    bytes.as_mut_ptr(),
                    &mut length,
                )
            },
            "Read lobby member identity",
        )?;
        Ok(unsafe { CStr::from_ptr(bytes.as_ptr()) }.to_str()?.into())
    }
    pub fn metadata_tick(&mut self, control: &mut Control) -> Result<()> {
        if !control.enabled || !self.ready || self.closing {
            return Ok(());
        }
        if let Err(result) = self.metadata.complete() {
            self.client.check(
                result,
                "Publish lobby setup/readiness (check Lobby update permissions)",
            )?;
        }
        ensure!(
            self.metadata
                .pending
                .as_ref()
                .is_none_or(|(_, _, at)| at.elapsed() < Duration::from_secs(15)),
            "Publishing lobby setup timed out"
        );
        if self
            .metadata
            .polled
            .is_some_and(|at| at.elapsed() < Duration::from_millis(200))
        {
            return Ok(());
        }
        self.metadata.polled = Some(Instant::now());
        control.view = self.read_view()?;
        if let Some(selection) = &self.discovery
            && let Some(setup) = &control.view.setup
        {
            selection.validate_join(setup, &control.view.members)?;
            self.discovery = None;
        }
        let setup = if self.invitation.is_none() {
            control
                .setup
                .as_ref()
                .map(|s| -> Result<String> {
                    s.validate()?;
                    serde_json::to_string(s).map_err(Into::into)
                })
                .transpose()?
                .unwrap_or_default()
        } else {
            String::new()
        };
        let member = control
            .member
            .as_ref()
            .map(serde_json::to_string)
            .transpose()?
            .unwrap_or_default();
        ensure!(
            setup.len() <= crate::eos::roster::MAX_SETUP_BYTES && member.len() <= 1000,
            "Lobby metadata exceeds its limit"
        );
        let public = self
            .invitation
            .is_none()
            .then_some(control.public_lobby.unwrap_or(self.public));
        let publication = self.metadata.publication(setup.clone(), member.clone());
        if publication.is_some() || self.metadata.visibility_changed(public) {
            let (setup, member) = publication.unwrap_or((setup, member));
            if let Some(public) = public {
                self.public = public;
                self.tick_discovery_ping();
            }
            self.publish(&setup, &member, public)?;
            self.metadata.pending_public = public;
            self.metadata.pending = Some((setup, member, Instant::now()));
        }
        Ok(())
    }
    fn read_view(&self) -> Result<View> {
        let members = self.members()?;
        let mut details = ptr::null_mut();
        self.client.check(
            unsafe {
                (self.client.api.EOS_Lobby_CopyLobbyDetailsHandle)(
                    self.handle,
                    &EOS_Lobby_CopyLobbyDetailsHandleOptions {
                        ApiVersion: EOS_LOBBY_COPYLOBBYDETAILSHANDLE_API_LATEST as i32,
                        LobbyId: self.id.as_ref().unwrap().as_ptr(),
                        LocalUserId: self.client.local,
                    },
                    &mut details,
                )
            },
            "Read lobby setup",
        )?;
        let result = (|| -> Result<View> {
            if self.discovery.is_some() {
                let advertised = self.client.advertisement(details)?;
                ensure!(
                    advertised.invitation.host == self.invitation.as_ref().unwrap().host
                        && advertised.invitation.socket == self.socket_name,
                    "Race host or connection changed. Refresh public races."
                );
            }
            let mut view = View {
                local: self.user_text(self.client.local as usize)?,
                owner: self.user_text(self.owner)?,
                ..Default::default()
            };
            let mut info = ptr::null_mut();
            self.client.check(
                unsafe {
                    (self.client.api.EOS_LobbyDetails_CopyInfo)(
                        details,
                        &EOS_LobbyDetails_CopyInfoOptions {
                            ApiVersion: EOS_LOBBYDETAILS_COPYINFO_API_LATEST as i32,
                        },
                        &mut info,
                    )
                },
                "Read lobby visibility",
            )?;
            ensure!(!info.is_null(), "Missing lobby information");
            unsafe {
                view.public_lobby =
                    (*info).PermissionLevel == EOS_ELobbyPermissionLevel_EOS_LPL_PUBLICADVERTISED;
                (self.client.api.EOS_LobbyDetails_Info_Release)(info);
            }
            view.setup = self.client.lobby_setup(details)?;
            for id in members {
                let text = self.user_text(id)?;
                // A malformed member-owned value must disable that member's
                // Ready state, not close every other participant's lobby.
                if let Some(value) = self
                    .client
                    .lobby_attribute(details, Some(id), "rr_ready")
                    .unwrap_or_else(|_| Some(String::new()))
                {
                    let state = serde_json::from_str::<Member>(&value)
                        .ok()
                        .filter(|m| m.validate().is_ok())
                        .unwrap_or_else(|| Member {
                            error: "Invalid readiness data".into(),
                            ..Default::default()
                        });
                    view.states.insert(text.clone(), state);
                }
                view.members.push(text);
            }
            Ok(view)
        })();
        unsafe {
            (self.client.api.EOS_LobbyDetails_Release)(details);
        }
        result
    }
    fn publish(&mut self, setup: &str, member: &str, public: Option<bool>) -> Result<()> {
        let mut handle = ptr::null_mut();
        self.client.check(
            unsafe {
                (self.client.api.EOS_Lobby_UpdateLobbyModification)(
                    self.handle,
                    &EOS_Lobby_UpdateLobbyModificationOptions {
                        ApiVersion: EOS_LOBBY_UPDATELOBBYMODIFICATION_API_LATEST as i32,
                        LobbyId: self.id.as_ref().unwrap().as_ptr(),
                        LocalUserId: self.client.local,
                    },
                    &mut handle,
                )
            },
            "Edit lobby metadata",
        )?;
        let result = (|| -> Result<()> {
            if let Some(public) = public {
                self.client.check(
                    unsafe {
                        (self.client.api.EOS_LobbyModification_SetPermissionLevel)(
                            handle,
                            &EOS_LobbyModification_SetPermissionLevelOptions {
                                ApiVersion: EOS_LOBBYMODIFICATION_SETPERMISSIONLEVEL_API_LATEST
                                    as i32,
                                PermissionLevel: if public {
                                    EOS_ELobbyPermissionLevel_EOS_LPL_PUBLICADVERTISED
                                } else {
                                    EOS_ELobbyPermissionLevel_EOS_LPL_INVITEONLY
                                },
                            },
                        )
                    },
                    "Change lobby visibility",
                )?;
                self.client.check(
                    unsafe {
                        (self.client.api.EOS_LobbyModification_SetBucketId)(
                            handle,
                            &EOS_LobbyModification_SetBucketIdOptions {
                                ApiVersion: EOS_LOBBYMODIFICATION_SETBUCKETID_API_LATEST as i32,
                                BucketId: if public {
                                    c"ReverseRallyPublic1".as_ptr()
                                } else {
                                    c"ReverseRallyPrivate1".as_ptr()
                                },
                            },
                        )
                    },
                    "Change lobby search bucket",
                )?;
            }
            if !setup.is_empty() {
                let hex = crate::assets::hex(setup.as_bytes());
                let chunks: Vec<_> = hex.as_bytes().chunks(900).collect();
                self.add_attribute(handle, false, "rr_setup_count", &chunks.len().to_string())?;
                for (i, chunk) in chunks.iter().enumerate() {
                    self.add_attribute(
                        handle,
                        false,
                        &format!("rr_setup_{i}"),
                        std::str::from_utf8(chunk)?,
                    )?;
                }
                let s: Setup = serde_json::from_str(setup)?;
                self.add_attribute(handle, false, "rr_revision", &s.revision.to_string())?;
                self.add_attribute(handle, false, "rr_build", &s.build)?;
                self.add_attribute(handle, false, "rr_protocol", crate::lan::PROTOCOL)?;
                if self.public {
                    self.add_attribute(handle, false, "rr_socket", &self.socket_name)?;
                    if self.discovery_ping.is_some() {
                        self.add_attribute(
                            handle,
                            false,
                            "rr_ping",
                            &super::super::discovery_ping::socket_name(&self.socket_name),
                        )?;
                    }
                }
                self.add_attribute(
                    handle,
                    false,
                    "rr_joinable",
                    if s.editing { "false" } else { "true" },
                )?;
                self.add_attribute(
                    handle,
                    false,
                    "rr_cap",
                    &crate::lan::MEMBER_LIMIT.to_string(),
                )?;
            }
            if !member.is_empty() {
                self.add_attribute(handle, true, "rr_ready", member)?;
            }
            unsafe {
                (self.client.api.EOS_Lobby_UpdateLobby)(
                    self.handle,
                    &EOS_Lobby_UpdateLobbyOptions {
                        ApiVersion: EOS_LOBBY_UPDATELOBBY_API_LATEST as i32,
                        LobbyModificationHandle: handle,
                    },
                    (&mut *self.metadata.result as *mut Option<EOS_EResult>).cast(),
                    Some(updated),
                );
            }
            Ok(())
        })();
        unsafe {
            (self.client.api.EOS_LobbyModification_Release)(handle);
        }
        result
    }
    fn add_attribute(
        &self,
        handle: EOS_HLobbyModification,
        member: bool,
        key: &str,
        value: &str,
    ) -> Result<()> {
        let key = CString::new(key)?;
        let value = CString::new(value)?;
        let mut data: EOS_Lobby_AttributeData = unsafe { std::mem::zeroed() };
        data.ApiVersion = EOS_LOBBY_ATTRIBUTEDATA_API_LATEST as i32;
        data.Key = key.as_ptr();
        data.ValueType = EOS_EAttributeType_EOS_AT_STRING;
        data.Value.AsUtf8 = value.as_ptr();
        let result = unsafe {
            if member {
                (self.client.api.EOS_LobbyModification_AddMemberAttribute)(
                    handle,
                    &EOS_LobbyModification_AddMemberAttributeOptions {
                        ApiVersion: EOS_LOBBYMODIFICATION_ADDMEMBERATTRIBUTE_API_LATEST as i32,
                        Attribute: &data,
                        Visibility: EOS_ELobbyAttributeVisibility_EOS_LAT_PUBLIC,
                    },
                )
            } else {
                (self.client.api.EOS_LobbyModification_AddAttribute)(
                    handle,
                    &EOS_LobbyModification_AddAttributeOptions {
                        ApiVersion: EOS_LOBBYMODIFICATION_ADDATTRIBUTE_API_LATEST as i32,
                        Attribute: &data,
                        Visibility: EOS_ELobbyAttributeVisibility_EOS_LAT_PUBLIC,
                    },
                )
            }
        };
        self.client.check(result, "Set lobby attribute")
    }
}

impl Client {
    pub(in crate::eos_sdk) fn lobby_attribute(
        &self,
        details: EOS_HLobbyDetails,
        member: Option<usize>,
        key: &str,
    ) -> Result<Option<String>> {
        let key = CString::new(key)?;
        let mut attr = ptr::null_mut();
        let result = unsafe {
            if let Some(id) = member {
                (self.api.EOS_LobbyDetails_CopyMemberAttributeByKey)(
                    details,
                    &EOS_LobbyDetails_CopyMemberAttributeByKeyOptions {
                        ApiVersion: EOS_LOBBYDETAILS_COPYMEMBERATTRIBUTEBYKEY_API_LATEST as i32,
                        TargetUserId: id as EOS_ProductUserId,
                        AttrKey: key.as_ptr(),
                    },
                    &mut attr,
                )
            } else {
                (self.api.EOS_LobbyDetails_CopyAttributeByKey)(
                    details,
                    &EOS_LobbyDetails_CopyAttributeByKeyOptions {
                        ApiVersion: EOS_LOBBYDETAILS_COPYATTRIBUTEBYKEY_API_LATEST as i32,
                        AttrKey: key.as_ptr(),
                    },
                    &mut attr,
                )
            }
        };
        if result == EOS_EResult_EOS_NotFound {
            return Ok(None);
        }
        self.check(result, "Read lobby attribute")?;
        let value = (|| -> Result<String> {
            unsafe {
                ensure!(
                    !attr.is_null() && !(*attr).Data.is_null(),
                    "Invalid lobby attribute"
                );
                let data = &*(*attr).Data;
                ensure!(
                    data.ValueType == EOS_EAttributeType_EOS_AT_STRING
                        && !data.Value.AsUtf8.is_null(),
                    "Invalid lobby attribute type"
                );
                let text = CStr::from_ptr(data.Value.AsUtf8).to_str()?;
                ensure!(text.len() <= 1000, "Oversized lobby attribute");
                Ok(text.into())
            }
        })();
        unsafe {
            (self.api.EOS_Lobby_Attribute_Release)(attr);
        }
        value.map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn readiness(revision: u64, ready: bool) -> String {
        serde_json::to_string(&Member {
            revision,
            ready,
            ..Default::default()
        })
        .unwrap()
    }

    #[test]
    fn returning_guest_suspends_updates_until_next_setup_then_requires_fresh_readiness() {
        let previous = readiness(5, true);
        let mut metadata = Metadata {
            published: (String::new(), previous.clone()),
            ..Default::default()
        };
        // Results -> lobby clears Control.member while the host still races.
        assert!(metadata.publication(String::new(), String::new()).is_none());
        assert_eq!(metadata.published.1, previous);
        // The host returns with a new revision. Its initial not-ready member
        // state must still be published, followed by an explicit Ready action.
        for ready in [false, true] {
            let member = readiness(6, ready);
            let (setup, published_member) =
                metadata.publication(String::new(), member.clone()).unwrap();
            metadata.pending = Some((setup, published_member, Instant::now()));
            assert!(
                metadata
                    .publication(String::new(), member.clone())
                    .is_none()
            );
            *metadata.result = Some(EOS_EResult_EOS_Success);
            metadata.complete().unwrap();
            assert_eq!(metadata.published.1, member);
            assert!(metadata.publication(String::new(), member).is_none());
        }
    }

    #[test]
    fn unchanged_update_completes_pending_publication_and_allows_next_revision() {
        for result in [EOS_EResult_EOS_Success, EOS_EResult_EOS_NoChange] {
            let mut metadata = Metadata {
                pending: Some(("setup-6".into(), readiness(6, false), Instant::now())),
                ..Default::default()
            };
            assert!(!metadata.callbacks_complete());
            unsafe {
                updated(&EOS_Lobby_UpdateLobbyCallbackInfo {
                    ResultCode: result,
                    ClientData: (&mut *metadata.result as *mut Option<EOS_EResult>).cast(),
                    LobbyId: ptr::null(),
                });
            }
            assert!(metadata.callbacks_complete());
            metadata.complete().unwrap();
            assert!(metadata.pending.is_none());
            assert!(metadata.result.is_none());
            assert!(
                metadata
                    .publication("setup-6".into(), readiness(6, false))
                    .is_none()
            );
            // Clearing just the member request must not resubmit the host's setup.
            assert!(
                metadata
                    .publication("setup-6".into(), String::new())
                    .is_none()
            );
            assert_eq!(
                metadata.publication("setup-7".into(), readiness(7, false)),
                Some(("setup-7".into(), readiness(7, false)))
            );
        }
    }

    #[test]
    fn failed_update_does_not_acknowledge_metadata_or_hide_permissions_errors() {
        for result in [
            EOS_EResult_EOS_AccessDenied,
            EOS_EResult_EOS_MissingPermissions,
            EOS_EResult_EOS_NoConnection,
        ] {
            let mut metadata = Metadata {
                pending: Some((String::new(), readiness(6, false), Instant::now())),
                ..Default::default()
            };
            *metadata.result = Some(result);
            assert_eq!(metadata.complete(), Err(result));
            assert!(metadata.pending.is_some());
            assert_eq!(metadata.published, (String::new(), String::new()));
        }
    }
    #[test]
    fn visibility_only_changes_publish_until_acknowledged_and_keep_later_toggles() {
        let member = readiness(6, true);
        let mut metadata = Metadata {
            published: ("setup-6".into(), member.clone()),
            published_public: Some(false),
            ..Default::default()
        };
        assert!(!metadata.visibility_changed(None));
        assert!(!metadata.visibility_changed(Some(false)));
        assert!(metadata.visibility_changed(Some(true)));
        assert!(
            metadata
                .publication("setup-6".into(), member.clone())
                .is_none()
        );
        metadata.pending = Some(("setup-6".into(), member.clone(), Instant::now()));
        metadata.pending_public = Some(true);
        assert!(!metadata.visibility_changed(Some(false)));
        *metadata.result = Some(EOS_EResult_EOS_Success);
        metadata.complete().unwrap();
        assert!(!metadata.visibility_changed(Some(true)));
        assert!(metadata.visibility_changed(Some(false)));
        assert_eq!(metadata.published, ("setup-6".into(), member));
    }
}
