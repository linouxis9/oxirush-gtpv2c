/// Returns whether the type is an initial message (Table 6.1-1).
pub fn is_initial(message_type: u8) -> bool {
    matches!(message_type, 1 | 32 | 34 | 36 | 38 | 40 | 64 | 66 | 68 | 70 | 71 | 72 | 73 | 95 | 97 | 99 | 101 | 103 | 128 | 130 | 133 | 135 | 137 | 139 | 141 | 149 | 151 | 152 | 153 | 155 | 157 | 158 | 160 | 162 | 164 | 166 | 168 | 170 | 176 | 179 | 200 | 211 | 231 | 233 | 235)
}

/// Whether a message of this type has a reply, whose type is the next number (§4.2.5).
pub(crate) fn has_reply(message_type: u8) -> bool {
    matches!(message_type, 1 | 32 | 34 | 36 | 38 | 40 | 64 | 66 | 68 | 95 | 97 | 99 | 101 | 103 | 128 | 130 | 131 | 133 | 135 | 137 | 139 | 149 | 153 | 155 | 158 | 160 | 162 | 164 | 166 | 168 | 170 | 176 | 179 | 200 | 211 | 231 | 233 | 235)
}

/// Whether the type is a command, whose sequence number has its first bit set (§7.6).
#[cfg(feature = "node")]
pub(crate) fn is_command(message_type: u8) -> bool {
    matches!(message_type, 64 | 66 | 68)
}

/// Whether a request of this type can be the reply to a command (§4.2.5).
#[cfg(feature = "node")]
pub(crate) fn follows_command(message_type: u8) -> bool {
    matches!(message_type, 95 | 97 | 99)
}

impl Body<'_> {
    /// Returns the Cause of the message, if it has one.
    pub fn cause(&self) -> Option<CauseValue> {
        let cause = match self {
            Self::CreateSessionResponse(body) => &body.cause,
            Self::CreateBearerResponse(body) => &body.cause,
            Self::BearerResourceFailureIndication(body) => &body.cause,
            Self::ModifyBearerResponse(body) => &body.cause,
            Self::DeleteSessionRequest(body) => &body.cause,
            Self::DeleteBearerRequest(body) => &body.cause,
            Self::DeleteSessionResponse(body) => &body.cause,
            Self::DeleteBearerResponse(body) => &body.cause,
            Self::DownlinkDataNotification(body) => &body.cause,
            Self::DownlinkDataNotificationAcknowledge(body) => &body.cause,
            Self::DownlinkDataNotificationFailureIndication(body) => &body.cause,
            Self::DeleteIndirectDataForwardingTunnelResponse(body) => &body.cause,
            Self::ModifyBearerFailureIndication(body) => &body.cause,
            Self::UpdateBearerResponse(body) => &body.cause,
            Self::DeleteBearerFailureIndication(body) => &body.cause,
            Self::CreateIndirectDataForwardingTunnelResponse(body) => &body.cause,
            Self::ReleaseAccessBearersResponse(body) => &body.cause,
            Self::ModifyAccessBearersResponse(body) => &body.cause,
            Self::RemoteUeReportAcknowledge(body) => &body.cause,
            Self::ForwardRelocationResponse(body) => &body.cause,
            Self::ForwardRelocationCompleteAcknowledge(body) => &body.cause,
            Self::ContextResponse(body) => &body.cause,
            Self::ContextAcknowledge(body) => &body.cause,
            Self::IdentificationResponse(body) => &body.cause,
            Self::ForwardAccessContextAcknowledge(body) => &body.cause,
            Self::DetachNotification(body) => &body.cause,
            Self::DetachAcknowledge(body) => &body.cause,
            Self::ChangeNotificationResponse(body) => &body.cause,
            Self::RelocationCancelResponse(body) => &body.cause,
            Self::UeRegistrationQueryResponse(body) => &body.cause,
            Self::SuspendAcknowledge(body) => &body.cause,
            Self::ResumeAcknowledge(body) => &body.cause,
            Self::AlertMmeAcknowledge(body) => &body.cause,
            Self::UeActivityAcknowledge(body) => &body.cause,
            Self::CreateForwardingTunnelResponse(body) => &body.cause,
            Self::DeletePdnConnectionSetResponse(body) => &body.cause,
            Self::UpdatePdnConnectionSetResponse(body) => &body.cause,
            Self::PgwRestartNotification(body) => &body.cause,
            Self::PgwRestartNotificationAcknowledge(body) => &body.cause,
            Self::PgwDownlinkTriggeringAcknowledge(body) => &body.cause,
            Self::MbmsSessionStartResponse(body) => &body.cause,
            Self::MbmsSessionUpdateResponse(body) => &body.cause,
            Self::MbmsSessionStopResponse(body) => &body.cause,
            _ => return None,
        };
        cause.as_ref().map(|cause| cause.value)
    }
}

impl Body<'_> {
    /// Returns the Restart Counter of the message, if it has a Recovery.
    pub fn recovery(&self) -> Option<u8> {
        let recovery = match self {
            Self::EchoRequest(body) => &body.recovery,
            Self::EchoResponse(body) => &body.recovery,
            Self::CreateSessionRequest(body) => &body.recovery,
            Self::CreateSessionResponse(body) => &body.recovery,
            Self::CreateBearerResponse(body) => &body.recovery,
            Self::BearerResourceFailureIndication(body) => &body.recovery,
            Self::ModifyBearerRequest(body) => &body.recovery,
            Self::ModifyBearerResponse(body) => &body.recovery,
            Self::DeleteSessionResponse(body) => &body.recovery,
            Self::DeleteBearerResponse(body) => &body.recovery,
            Self::DownlinkDataNotificationAcknowledge(body) => &body.recovery,
            Self::DeleteIndirectDataForwardingTunnelResponse(body) => &body.recovery,
            Self::ModifyBearerFailureIndication(body) => &body.recovery,
            Self::UpdateBearerResponse(body) => &body.recovery,
            Self::DeleteBearerFailureIndication(body) => &body.recovery,
            Self::CreateIndirectDataForwardingTunnelRequest(body) => &body.recovery,
            Self::CreateIndirectDataForwardingTunnelResponse(body) => &body.recovery,
            Self::ReleaseAccessBearersResponse(body) => &body.recovery,
            Self::ModifyAccessBearersRequest(body) => &body.recovery,
            Self::ModifyAccessBearersResponse(body) => &body.recovery,
            Self::ForwardRelocationRequest(body) => &body.recovery,
            Self::ForwardRelocationCompleteAcknowledge(body) => &body.recovery,
            Self::DetachAcknowledge(body) => &body.recovery,
            Self::DeletePdnConnectionSetResponse(body) => &body.recovery,
            Self::UpdatePdnConnectionSetResponse(body) => &body.recovery,
            Self::MbmsSessionStartRequest(body) => &body.recovery,
            Self::MbmsSessionStartResponse(body) => &body.recovery,
            Self::MbmsSessionUpdateResponse(body) => &body.recovery,
            Self::MbmsSessionStopResponse(body) => &body.recovery,
            _ => return None,
        };
        recovery.as_ref().map(|recovery| recovery.value)
    }
}

#[cfg(feature = "node")]
impl Body<'_> {
    /// The F-TEID that the sender gives for itself, in a message that can have a Recovery.
    pub(crate) fn sender(&self) -> Option<&crate::FTeid> {
        match self {
            Self::CreateSessionRequest(body) => body.sender_f_teid_for_control_plane.as_ref(),
            Self::CreateSessionResponse(body) => body.sender_f_teid_for_control_plane.as_ref(),
            Self::ModifyBearerRequest(body) => body.sender_f_teid_for_control_plane.as_ref(),
            Self::CreateIndirectDataForwardingTunnelRequest(body) => body.sender_f_teid_for_control_plane.as_ref(),
            Self::CreateIndirectDataForwardingTunnelResponse(body) => body.sender_f_teid_for_control_plane.as_ref(),
            Self::ModifyAccessBearersRequest(body) => body.sender_f_teid_for_control_plane.as_ref(),
            Self::ForwardRelocationRequest(body) => body.sender_f_teid_for_control_plane.as_ref(),
            Self::MbmsSessionStartRequest(body) => body.sender_f_teid_for_control_plane.as_ref(),
            Self::MbmsSessionStartResponse(body) => body.sender_f_teid_for_control_plane.as_ref(),
            _ => None,
        }
    }
}

rejections! {
    33 CreateSessionResponse;
    96 CreateBearerResponse;
    69 BearerResourceFailureIndication;
    35 ModifyBearerResponse;
    37 DeleteSessionResponse;
    100 DeleteBearerResponse;
    177 DownlinkDataNotificationAcknowledge;
    169 DeleteIndirectDataForwardingTunnelResponse;
    65 ModifyBearerFailureIndication;
    98 UpdateBearerResponse;
    67 DeleteBearerFailureIndication;
    167 CreateIndirectDataForwardingTunnelResponse;
    171 ReleaseAccessBearersResponse;
    212 ModifyAccessBearersResponse;
    41 RemoteUeReportAcknowledge;
    134 ForwardRelocationResponse;
    136 ForwardRelocationCompleteAcknowledge;
    131 ContextResponse;
    132 ContextAcknowledge;
    129 IdentificationResponse;
    138 ForwardAccessContextAcknowledge;
    150 DetachAcknowledge;
    39 ChangeNotificationResponse;
    140 RelocationCancelResponse;
    /// Add the IMSI of the request (§6.1.1).
    159 UeRegistrationQueryResponse;
    163 SuspendAcknowledge;
    165 ResumeAcknowledge;
    154 AlertMmeAcknowledge;
    156 UeActivityAcknowledge;
    161 CreateForwardingTunnelResponse;
    102 DeletePdnConnectionSetResponse;
    201 UpdatePdnConnectionSetResponse;
    180 PgwRestartNotificationAcknowledge;
    104 PgwDownlinkTriggeringAcknowledge;
    232 MbmsSessionStartResponse;
    234 MbmsSessionUpdateResponse;
    236 MbmsSessionStopResponse;
}

gtpv2c_messages! {
    1 EchoRequest [],
    2 EchoResponse [],
    3 VersionNotSupportedIndication [],
    32 CreateSessionRequest [],
    33 CreateSessionResponse [],
    34 ModifyBearerRequest [],
    35 ModifyBearerResponse [],
    36 DeleteSessionRequest [],
    37 DeleteSessionResponse [],
    38 ChangeNotificationRequest [],
    39 ChangeNotificationResponse [],
    40 RemoteUeReportNotification [],
    41 RemoteUeReportAcknowledge [],
    64 ModifyBearerCommand [],
    65 ModifyBearerFailureIndication [],
    66 DeleteBearerCommand [],
    67 DeleteBearerFailureIndication [],
    68 BearerResourceCommand [],
    69 BearerResourceFailureIndication [],
    70 DownlinkDataNotificationFailureIndication [],
    71 TraceSessionActivation [],
    72 TraceSessionDeactivation [],
    73 StopPagingIndication [],
    95 CreateBearerRequest [],
    96 CreateBearerResponse [],
    97 UpdateBearerRequest [],
    98 UpdateBearerResponse [],
    99 DeleteBearerRequest [],
    100 DeleteBearerResponse [],
    101 DeletePdnConnectionSetRequest [],
    102 DeletePdnConnectionSetResponse [],
    103 PgwDownlinkTriggeringNotification [],
    104 PgwDownlinkTriggeringAcknowledge [],
    128 IdentificationRequest [],
    129 IdentificationResponse [],
    130 ContextRequest [],
    131 ContextResponse [],
    132 ContextAcknowledge [],
    133 ForwardRelocationRequest [],
    134 ForwardRelocationResponse [],
    135 ForwardRelocationCompleteNotification [],
    136 ForwardRelocationCompleteAcknowledge [],
    137 ForwardAccessContextNotification [],
    138 ForwardAccessContextAcknowledge [],
    139 RelocationCancelRequest [],
    140 RelocationCancelResponse [],
    141 ConfigurationTransferTunnel [],
    149 DetachNotification [],
    150 DetachAcknowledge [],
    151 CsPagingIndication [],
    152 RanInformationRelay [],
    153 AlertMmeNotification [],
    154 AlertMmeAcknowledge [],
    155 UeActivityNotification [],
    156 UeActivityAcknowledge [],
    157 IsrStatusIndication [],
    158 UeRegistrationQueryRequest [],
    159 UeRegistrationQueryResponse [],
    160 CreateForwardingTunnelRequest [],
    161 CreateForwardingTunnelResponse [],
    162 SuspendNotification [],
    163 SuspendAcknowledge [],
    164 ResumeNotification [],
    165 ResumeAcknowledge [],
    166 CreateIndirectDataForwardingTunnelRequest [],
    167 CreateIndirectDataForwardingTunnelResponse [],
    168 DeleteIndirectDataForwardingTunnelRequest [],
    169 DeleteIndirectDataForwardingTunnelResponse [],
    170 ReleaseAccessBearersRequest [],
    171 ReleaseAccessBearersResponse [],
    176 DownlinkDataNotification [],
    177 DownlinkDataNotificationAcknowledge [],
    179 PgwRestartNotification [],
    180 PgwRestartNotificationAcknowledge [],
    200 UpdatePdnConnectionSetRequest [],
    201 UpdatePdnConnectionSetResponse [],
    211 ModifyAccessBearersRequest [],
    212 ModifyAccessBearersResponse [],
    231 MbmsSessionStartRequest [],
    232 MbmsSessionStartResponse [],
    233 MbmsSessionUpdateRequest [],
    234 MbmsSessionUpdateResponse [],
    235 MbmsSessionStopRequest [],
    236 MbmsSessionStopResponse [],
}
