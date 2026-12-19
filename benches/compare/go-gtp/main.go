// go-gtp WORKLOAD ROUNDS HEX: a workload of go-gtp v0.8.12's gtpv2 on a message, ROUNDS
// times, and the time of a round, which is a note, with the allocations of one round that
// the Go runtime counts. `decode` is message.Parse, which frames every IE and grouped IE
// and keeps each value as its octets; `read` is message.Parse, then the values that the
// crate's `read` takes, through go-gtp's accessors; `encode` is MarshalTo of the parsed
// message into a buffer made for it; `encode_into` is MarshalTo into one buffer that each
// round uses again.
package main

import (
	"encoding/hex"
	"fmt"
	"os"
	"runtime"
	"strconv"
	"time"

	"github.com/wmnsk/go-gtp/gtpv2/ie"
	"github.com/wmnsk/go-gtp/gtpv2/message"
)

var sink uint64

func main() {
	if len(os.Args) != 4 {
		fmt.Fprintln(os.Stderr, "go-gtp WORKLOAD ROUNDS HEX")
		os.Exit(2)
	}
	rounds, _ := strconv.Atoi(os.Args[2])
	octets, _ := hex.DecodeString(os.Args[3])
	parsed, err := message.Parse(octets)
	if err != nil {
		fmt.Fprintln(os.Stderr, "go-gtp does not parse the message:", err)
		os.Exit(1)
	}
	call := func() {
		if _, err := message.Parse(octets); err != nil {
			panic(err)
		}
	}
	buffer := make([]byte, parsed.MarshalLen())
	switch os.Args[1] {
	case "decode":
	case "read":
		call = func() {
			m, err := message.Parse(octets)
			if err != nil {
				panic(err)
			}
			sink += read(m)
		}
	case "encode":
		call = func() {
			out := make([]byte, parsed.MarshalLen())
			if err := parsed.MarshalTo(out); err != nil {
				panic(err)
			}
			sink += uint64(len(out))
		}
	case "encode_into":
		call = func() {
			out := buffer[:parsed.MarshalLen()]
			if err := parsed.MarshalTo(out); err != nil {
				panic(err)
			}
			sink += uint64(len(out))
		}
	default:
		fmt.Fprintln(os.Stderr, "no workload", os.Args[1])
		os.Exit(2)
	}
	var before, after runtime.MemStats
	runtime.ReadMemStats(&before)
	call()
	runtime.ReadMemStats(&after)
	started := time.Now()
	for i := 0; i < rounds; i++ {
		call()
	}
	elapsed := time.Since(started)
	fmt.Fprintf(os.Stderr, "%s: %.0f ns a round (a note), %d allocations\n", os.Args[1], float64(elapsed.Nanoseconds())/float64(max(rounds, 1)), after.Mallocs-before.Mallocs)
	fmt.Println(sink)
}

// The length of a value's octets and its first octet, as the crate's `read` takes them.
func octets(i *ie.IE) uint64 {
	if i == nil || len(i.Payload) == 0 {
		return 0
	}
	return uint64(len(i.Payload)) + uint64(i.Payload[0])
}

func fteid(i *ie.IE) uint64 {
	if i == nil {
		return 0
	}
	teid, _ := i.TEID()
	kind, _ := i.InterfaceType()
	sum := uint64(teid) + uint64(kind)
	if address, err := i.IPv4(); err == nil {
		sum += uint64(address[0])<<24 | uint64(address[1])<<16 | uint64(address[2])<<8 | uint64(address[3])
	}
	return sum
}

func paa(i *ie.IE) uint64 {
	if i == nil {
		return 0
	}
	if address, err := i.IPv4(); err == nil {
		return uint64(address[0])<<24 | uint64(address[1])<<16 | uint64(address[2])<<8 | uint64(address[3])
	}
	return 0
}

func ambr(i *ie.IE) uint64 {
	if i == nil {
		return 0
	}
	up, _ := i.AggregateMaximumBitRateUp()
	down, _ := i.AggregateMaximumBitRateDown()
	return uint64(up) + uint64(down)
}

func u8(value uint8, _ error) uint64 { return uint64(value) }

func read(m message.Message) uint64 {
	sum := uint64(m.Sequence())
	switch request := m.(type) {
	case *message.CreateSessionRequest:
		sum += octets(request.IMSI) + octets(request.MSISDN) + octets(request.MEI)
		if request.RATType != nil {
			sum += u8(request.RATType.RATType())
		}
		sum += fteid(request.SenderFTEIDC) + fteid(request.PGWS5S8FTEIDC)
		sum += octets(request.APN)
		if request.SelectionMode != nil {
			sum += u8(request.SelectionMode.SelectionMode())
		}
		if request.PDNType != nil {
			sum += u8(request.PDNType.PDNType())
		}
		sum += paa(request.PAA) + ambr(request.AMBR) + octets(request.PCO)
		for _, bearer := range request.BearerContextsToBeCreated {
			for _, child := range bearer.ChildIEs {
				switch {
				case child.Type == ie.EPSBearerID:
					sum += u8(child.EPSBearerID())
				case child.Type == ie.BearerQoS:
					qci, _ := child.QCILabel()
					pl, _ := child.PriorityLevel()
					mbr, _ := child.MBRForUplink()
					sum += uint64(qci) + uint64(pl) + mbr
				case child.Type == ie.FullyQualifiedTEID && (child.Instance() == 0 || child.Instance() == 2):
					sum += fteid(child)
				}
			}
		}
		if request.Recovery != nil {
			sum += u8(request.Recovery.Recovery())
		}
	case *message.CreateSessionResponse:
		if request.Cause != nil {
			sum += u8(request.Cause.Cause())
		}
		sum += fteid(request.SenderFTEIDC) + paa(request.PAA) + ambr(request.AMBR) + octets(request.PCO)
		for _, bearer := range request.BearerContextsCreated {
			for _, child := range bearer.ChildIEs {
				switch {
				case child.Type == ie.EPSBearerID:
					sum += u8(child.EPSBearerID())
				case child.Type == ie.Cause:
					sum += u8(child.Cause())
				case child.Type == ie.FullyQualifiedTEID && child.Instance() == 0:
					sum += fteid(child)
				}
			}
		}
	case *message.ModifyBearerRequest:
		for _, bearer := range request.BearerContextsToBeModified {
			for _, child := range bearer.ChildIEs {
				switch {
				case child.Type == ie.EPSBearerID:
					sum += u8(child.EPSBearerID())
				case child.Type == ie.FullyQualifiedTEID && child.Instance() == 0:
					sum += fteid(child)
				}
			}
		}
	}
	return sum
}
